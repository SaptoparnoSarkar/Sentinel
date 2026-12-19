use sentinel_core::activity::{Activity, DEFAULT_IDLE_MS, EndReason, Engine, Sample, input_age_ms};
use sentinel_core::store::{Result, Store, read_timeline};
use std::io;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{CloseHandle, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::Console::{CTRL_BREAK_EVENT, CTRL_C_EVENT, SetConsoleCtrlHandler};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::RemoteDesktop::{
    NOTIFY_FOR_THIS_SESSION, WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
};
use windows_sys::Win32::System::SystemInformation::GetTickCount64;
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

const POLL: Duration = Duration::from_secs(1);
const LOCKED: u32 = 1;
const SUSPENDED: u32 = 2;
const LOCK_EVENT: u32 = 4;
const SUSPEND_EVENT: u32 = 8;
static STOP: AtomicBool = AtomicBool::new(false);
static STATE: AtomicU32 = AtomicU32::new(0);

pub fn run() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let path = database_path()?;
    match args.first().map(String::as_str) {
        Some("track") => {
            let threshold = match args.as_slice() {
                [_] => DEFAULT_IDLE_MS,
                [_, flag, seconds] if flag == "--idle-seconds" => {
                    let seconds: u64 = seconds.parse()?;
                    seconds
                        .checked_mul(1000)
                        .filter(|value| *value > 0)
                        .ok_or("Idle threshold must be a positive number of seconds")?
                }
                _ => return Err("Usage: sentinel-tracker track [--idle-seconds N]".into()),
            };
            track(path, threshold)
        }
        Some("timeline") => {
            let now = utc_ms()?;
            let (from, to) = match args.as_slice() {
                [_] => (now - 86_400_000, now),
                [_, from, to] => (from.parse()?, to.parse()?),
                _ => {
                    return Err("Usage: sentinel-tracker timeline [FROM_UNIX_MS TO_UNIX_MS]".into());
                }
            };
            for session in read_timeline(&path, from, to)? {
                println!(
                    "{}..{} | {} ms | {:?} | {:?}",
                    session.start_ms,
                    session.end_ms,
                    session.duration_ms,
                    session.activity,
                    session.end_reason
                );
            }
            Ok(())
        }
        _ => {
            println!(
                "Sentinel Phase 1\n  track [--idle-seconds N]\n  timeline [FROM_UNIX_MS TO_UNIX_MS]"
            );
            Ok(())
        }
    }
}

fn database_path() -> Result<PathBuf> {
    let app_data = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA is unavailable")?;
    Ok(PathBuf::from(app_data).join("Sentinel").join("activity.db"))
}

fn utc_ms() -> Result<i64> {
    Ok(i64::try_from(
        SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis(),
    )?)
}

fn track(path: PathBuf, threshold: u64) -> Result<()> {
    std::fs::create_dir_all(path.parent().ok_or("Database directory is unavailable")?)?;
    let mut store = Store::open(&path, utc_ms()?)?;
    let notifications = Notifications::new()?;
    if unsafe { SetConsoleCtrlHandler(Some(console_handler), 1) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let started = Instant::now();
    let mut engine = Engine::new(threshold);
    let mut next_sample = Instant::now();
    let mut last_prune = started;
    let mut last_diagnostic = None;
    let mut unknown_count = 0_u64;
    let mut invalid_idle_count = 0_u64;
    println!("Sentinel tracking is active. Press Ctrl+C to stop.");
    println!(
        "SQLite: {} | idle threshold: {} seconds",
        path.display(),
        threshold / 1000
    );

    while !STOP.load(Ordering::Relaxed) {
        notifications.pump();
        let state = STATE.fetch_and(LOCKED | SUSPENDED, Ordering::SeqCst);
        if state & LOCK_EVENT != 0 {
            store.save(&engine.interrupt(EndReason::Locked))?;
            println!("Session lock observed.");
        }
        if state & SUSPEND_EVENT != 0 {
            store.save(&engine.interrupt(EndReason::Suspended))?;
            println!("System suspend observed.");
        }

        let now = Instant::now();
        if state & (LOCKED | SUSPENDED) == 0 && now >= next_sample {
            let utc = utc_ms()?;
            let foreground = foreground();
            let idle = idle_age();
            unknown_count += u64::from(foreground == Activity::Unknown);
            invalid_idle_count += u64::from(idle.is_none());
            let writes = engine.observe(Sample {
                utc_ms: utc,
                monotonic_ms: u64::try_from(started.elapsed().as_millis())?,
                foreground,
                input_idle_ms: idle,
            });
            store.save(&writes)?;
            if last_diagnostic
                .is_none_or(|last: Instant| now.duration_since(last) >= Duration::from_secs(10))
                || writes.len() > 1
            {
                let activity = engine.current().map(|session| &session.activity);
                let bytes = path.metadata().map(|metadata| metadata.len()).unwrap_or(0);
                println!(
                    "state={activity:?} last_sample_utc_ms={utc} database=ok bytes={bytes} unknown_foreground={unknown_count} invalid_idle={invalid_idle_count}"
                );
                last_diagnostic = Some(now);
            }
            next_sample = now + POLL;
        }

        if now.duration_since(last_prune) >= Duration::from_secs(3600) {
            store.prune(utc_ms()?)?;
            last_prune = now;
        }
        thread::sleep(Duration::from_millis(100));
    }

    store.save(&engine.interrupt(EndReason::Stopped))?;
    println!("Tracking stopped.");
    Ok(())
}

unsafe extern "system" fn console_handler(event: u32) -> i32 {
    if event == CTRL_C_EVENT || event == CTRL_BREAK_EVENT {
        STOP.store(true, Ordering::Relaxed);
        1
    } else {
        0
    }
}

fn foreground() -> Activity {
    // Query-only access, with no window title or executable path persisted.
    unsafe {
        let window = GetForegroundWindow();
        if window.is_null() {
            return Activity::Unknown;
        }
        let mut pid = 0;
        if GetWindowThreadProcessId(window, &mut pid) == 0 || pid == 0 {
            return Activity::Unknown;
        }
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return Activity::Unknown;
        }
        let mut buffer = vec![0_u16; 32_768];
        let mut length = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
        CloseHandle(process);
        if ok == 0 || GetForegroundWindow() != window {
            return Activity::Unknown;
        }
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        Activity::from_executable(&path)
    }
}

fn idle_age() -> Option<u64> {
    unsafe {
        let mut info = LASTINPUTINFO {
            cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32,
            dwTime: 0,
        };
        if GetLastInputInfo(&mut info) == 0 {
            return None;
        }
        input_age_ms(GetTickCount64() as u32, info.dwTime)
    }
}

// A hidden top-level window receives power and terminal-session events.
// Message-only windows cannot receive all broadcast power events.
struct Notifications(HWND);

impl Notifications {
    fn new() -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(null());
            if instance.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            let name = w!("SentinelTrackerNotifications");
            let class = WNDCLASSW {
                hInstance: instance,
                lpszClassName: name,
                lpfnWndProc: Some(window_proc),
                ..std::mem::zeroed()
            };
            if RegisterClassW(&class) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            let window = CreateWindowExW(
                0,
                name,
                name,
                0,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            if window.is_null() {
                return Err(io::Error::last_os_error().into());
            }
            if WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) == 0 {
                let error = io::Error::last_os_error();
                DestroyWindow(window);
                return Err(error.into());
            }
            Ok(Self(window))
        }
    }

    fn pump(&self) {
        unsafe {
            let mut message = std::mem::zeroed::<MSG>();
            while PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        }
    }
}

impl Drop for Notifications {
    fn drop(&mut self) {
        unsafe {
            WTSUnRegisterSessionNotification(self.0);
            DestroyWindow(self.0);
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_WTSSESSION_CHANGE => {
            match wparam as u32 {
                WTS_SESSION_LOCK => {
                    STATE.fetch_or(LOCKED | LOCK_EVENT, Ordering::SeqCst);
                }
                WTS_SESSION_UNLOCK => {
                    STATE.fetch_and(!LOCKED, Ordering::SeqCst);
                }
                _ => {}
            }
            0
        }
        WM_POWERBROADCAST => {
            match wparam as u32 {
                PBT_APMSUSPEND => {
                    STATE.fetch_or(SUSPENDED | SUSPEND_EVENT, Ordering::SeqCst);
                }
                PBT_APMRESUMEAUTOMATIC | PBT_APMRESUMESUSPEND => {
                    STATE.fetch_and(!SUSPENDED, Ordering::SeqCst);
                }
                _ => {}
            }
            1
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
