use sentinel_core::activity::{Activity, EndReason, Engine, Sample, input_age_ms};

fn sample(t: u64, app: &str, idle: u64) -> Sample {
    Sample {
        utc_ms: t as i64,
        monotonic_ms: t,
        foreground: Activity::from_executable(app),
        input_idle_ms: Some(idle),
    }
}

#[test]
fn coalesces_and_keeps_sampled_switches() {
    let mut engine = Engine::new(300_000);
    assert_eq!(engine.observe(sample(0, "a.exe", 0)).len(), 1);
    assert!(engine.observe(sample(1000, "a.exe", 1000)).is_empty());
    let writes = engine.observe(sample(2000, "b.exe", 0));
    assert_eq!(writes.len(), 2);
    assert_eq!(writes[0].duration_ms, 2000);
    assert_eq!(writes[0].end_reason, Some(EndReason::Switched));
    assert_eq!(writes[1].activity, Activity::App("b.exe".into()));
}

#[test]
fn idle_and_input_resume_use_confirmed_boundaries() {
    let mut engine = Engine::new(1500);
    engine.observe(sample(0, "a.exe", 0));
    engine.observe(sample(1000, "a.exe", 1000));
    let writes = engine.observe(sample(2000, "a.exe", 2000));
    assert_eq!(writes[0].duration_ms, 1500);
    assert_eq!(writes[1].activity, Activity::Idle);
    assert_eq!(writes[1].duration_ms, 500);
    let writes = engine.observe(sample(3000, "a.exe", 250));
    assert_eq!(writes[0].duration_ms, 1250);
    assert_eq!(writes[1].duration_ms, 250);
}

#[test]
fn gaps_and_clock_changes_do_not_credit_elapsed_time() {
    let mut engine = Engine::new(300_000);
    engine.observe(sample(1000, "a.exe", 0));
    engine.observe(sample(2000, "a.exe", 1000));
    let writes = engine.observe(sample(10_000, "a.exe", 0));
    assert_eq!(writes[0].duration_ms, 1000);
    assert_eq!(writes[0].end_reason, Some(EndReason::Gap));
    let mut jump = sample(11_000, "a.exe", 0);
    jump.utc_ms = 100;
    let writes = engine.observe(jump);
    assert_eq!(writes[0].duration_ms, 0);
    assert_eq!(writes[0].end_reason, Some(EndReason::ClockChange));
    assert_ne!(writes[0].clock_segment_id, writes[1].clock_segment_id);
}

#[test]
fn checkpoint_and_explicit_interrupt() {
    let mut engine = Engine::new(300_000);
    let first = engine.observe(sample(0, "a.exe", 0));
    for t in (1000..10_000).step_by(1000) {
        assert!(engine.observe(sample(t, "a.exe", 0)).is_empty());
    }
    let checkpoint = engine.observe(sample(10_000, "a.exe", 0));
    assert_eq!(checkpoint[0].id, first[0].id);
    assert_eq!(checkpoint[0].duration_ms, 10_000);
    let stopped = engine.interrupt(EndReason::Locked);
    assert_eq!(stopped[0].end_ms, 10_000);
    let resumed = engine.observe(sample(60_000, "a.exe", 0));
    assert_eq!(resumed[0].duration_ms, 0);
}

#[test]
fn handles_tick_wrap_and_future_values() {
    assert_eq!(input_age_ms(10, u32::MAX - 9), Some(20));
    assert_eq!(input_age_ms(10, 11), None);
}

#[test]
fn application_identity_uses_basename() {
    assert_eq!(
        Activity::from_executable(r"C:\Secret\APP.EXE"),
        Activity::App("app.exe".into())
    );
}
