use uuid::Uuid;

pub const DEFAULT_IDLE_MS: u64 = 300_000;
pub const CHECKPOINT_MS: u64 = 10_000;
const MAX_GAP_MS: u64 = 3_000;
const CLOCK_TOLERANCE_MS: u64 = 1_000;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Activity {
    App(String),
    Idle,
    Unknown,
}

impl Activity {
    pub fn from_executable(path: &str) -> Self {
        match path
            .rsplit(['\\', '/'])
            .next()
            .filter(|name| !name.is_empty())
        {
            Some(name) => Self::App(name.to_lowercase()),
            None => Self::Unknown,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EndReason {
    Switched,
    Idle,
    Resumed,
    Gap,
    ClockChange,
    Locked,
    Suspended,
    Stopped,
    Interrupted,
}

impl EndReason {
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Switched => "switched",
            Self::Idle => "idle",
            Self::Resumed => "resumed",
            Self::Gap => "gap",
            Self::ClockChange => "clock_change",
            Self::Locked => "locked",
            Self::Suspended => "suspended",
            Self::Stopped => "stopped",
            Self::Interrupted => "interrupted",
        }
    }

    pub(crate) fn parse(value: &str) -> Option<Self> {
        Some(match value {
            "switched" => Self::Switched,
            "idle" => Self::Idle,
            "resumed" => Self::Resumed,
            "gap" => Self::Gap,
            "clock_change" => Self::ClockChange,
            "locked" => Self::Locked,
            "suspended" => Self::Suspended,
            "stopped" => Self::Stopped,
            "interrupted" => Self::Interrupted,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Session {
    pub id: String,
    pub activity: Activity,
    pub clock_segment_id: String,
    pub start_ms: i64,
    pub end_ms: i64,
    pub duration_ms: u64,
    pub end_reason: Option<EndReason>,
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub utc_ms: i64,
    pub monotonic_ms: u64,
    pub foreground: Activity,
    pub input_idle_ms: Option<u64>,
}

impl Sample {
    fn state(&self, threshold: u64) -> Activity {
        match self.input_idle_ms {
            Some(age) if age >= threshold => Activity::Idle,
            Some(_) => self.foreground.clone(),
            None => Activity::Unknown,
        }
    }
}

/// Coalesces observed intervals. Only time bounded by continuous samples
/// contributes to duration.
pub struct Engine {
    idle_threshold_ms: u64,
    segment_id: String,
    previous: Option<Sample>,
    current: Option<Session>,
    last_checkpoint_ms: u64,
}

impl Engine {
    pub fn new(idle_threshold_ms: u64) -> Self {
        assert!(idle_threshold_ms > 0);
        Self {
            idle_threshold_ms,
            segment_id: Uuid::new_v4().to_string(),
            previous: None,
            current: None,
            last_checkpoint_ms: 0,
        }
    }

    pub fn current(&self) -> Option<&Session> {
        self.current.as_ref()
    }

    fn start(&mut self, activity: Activity, utc_ms: i64) {
        self.current = Some(Session {
            id: Uuid::new_v4().to_string(),
            activity,
            clock_segment_id: self.segment_id.clone(),
            start_ms: utc_ms,
            end_ms: utc_ms,
            duration_ms: 0,
            end_reason: None,
        });
    }

    fn extend(&mut self, utc_ms: i64, duration_ms: u64) {
        let session = self.current.as_mut().expect("session started");
        session.end_ms = utc_ms.max(session.end_ms);
        session.duration_ms += duration_ms;
    }

    fn finish(&mut self, reason: EndReason) -> Option<Session> {
        let mut session = self.current.take()?;
        session.end_reason = Some(reason);
        Some(session)
    }

    /// The returned batch must be committed atomically. Empty means that the
    /// active session has advanced but a periodic checkpoint is not due.
    pub fn observe(&mut self, sample: Sample) -> Vec<Session> {
        let state = sample.state(self.idle_threshold_ms);
        let mut writes = Vec::new();
        let Some(previous) = self.previous.take() else {
            self.start(state, sample.utc_ms);
            self.last_checkpoint_ms = sample.monotonic_ms;
            writes.push(self.current.clone().unwrap());
            self.previous = Some(sample);
            return writes;
        };

        if let Some(reason) = discontinuity(&previous, &sample) {
            writes.extend(self.finish(reason));
            self.segment_id = Uuid::new_v4().to_string();
            self.start(state, sample.utc_ms);
        } else {
            let elapsed = sample.monotonic_ms - previous.monotonic_ms;
            let old_state = self.current.as_ref().unwrap().activity.clone();
            if old_state == state {
                self.extend(sample.utc_ms, elapsed);
            } else {
                let offset = transition_offset(
                    &previous,
                    &sample,
                    &old_state,
                    &state,
                    self.idle_threshold_ms,
                    elapsed,
                );
                let boundary = previous.utc_ms
                    + (sample.utc_ms - previous.utc_ms) * offset as i64 / elapsed.max(1) as i64;
                self.extend(boundary, offset);
                let reason = if state == Activity::Idle {
                    EndReason::Idle
                } else if old_state == Activity::Idle {
                    EndReason::Resumed
                } else {
                    EndReason::Switched
                };
                writes.extend(self.finish(reason));
                self.start(state, boundary);
                self.extend(sample.utc_ms, elapsed - offset);
            }
        }

        if !writes.is_empty()
            || sample.monotonic_ms.saturating_sub(self.last_checkpoint_ms) >= CHECKPOINT_MS
        {
            self.last_checkpoint_ms = sample.monotonic_ms;
            writes.push(self.current.clone().unwrap());
        }

        self.previous = Some(sample);
        writes
    }

    /// Close at the last confirmed sample. Future observations start a new
    /// segment, without attributing time spent locked or suspended.
    pub fn interrupt(&mut self, reason: EndReason) -> Vec<Session> {
        self.previous = None;
        self.segment_id = Uuid::new_v4().to_string();
        self.finish(reason).into_iter().collect()
    }
}

fn discontinuity(previous: &Sample, sample: &Sample) -> Option<EndReason> {
    let Some(elapsed) = sample.monotonic_ms.checked_sub(previous.monotonic_ms) else {
        return Some(EndReason::ClockChange);
    };
    if elapsed > MAX_GAP_MS {
        return Some(EndReason::Gap);
    }
    let Some(wall_elapsed) = sample.utc_ms.checked_sub(previous.utc_ms) else {
        return Some(EndReason::ClockChange);
    };
    if wall_elapsed < 0 || wall_elapsed.abs_diff(elapsed as i64) > CLOCK_TOLERANCE_MS {
        return Some(EndReason::ClockChange);
    }
    None
}

fn transition_offset(
    previous: &Sample,
    sample: &Sample,
    old: &Activity,
    new: &Activity,
    threshold: u64,
    elapsed: u64,
) -> u64 {
    if *new == Activity::Idle
        && let (Some(before), Some(after)) = (previous.input_idle_ms, sample.input_idle_ms)
        && before.saturating_add(elapsed).abs_diff(after) <= 100
    {
        return threshold.saturating_sub(before).min(elapsed);
    }
    if *old == Activity::Idle
        && let Some(age) = sample.input_idle_ms
        && age < elapsed
    {
        return elapsed - age;
    }
    elapsed
}

/// Windows' input tick counter wraps at 32 bits. Reject apparent future
/// timestamps and other ages exceeding half a tick cycle.
pub fn input_age_ms(now: u32, last_input: u32) -> Option<u64> {
    let age = now.wrapping_sub(last_input);
    (age <= i32::MAX as u32).then_some(u64::from(age))
}
