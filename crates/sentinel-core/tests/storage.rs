use sentinel_core::activity::{Activity, EndReason, Engine, Sample};
use sentinel_core::store::{RETENTION_MS, Store, read_timeline};
use std::{fs, path::PathBuf};
use uuid::Uuid;

struct TestDatabase(PathBuf);

impl TestDatabase {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!("sentinel-test-{}", Uuid::new_v4()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn path(&self) -> PathBuf {
        self.0.join("test.db")
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn sample(t: i64) -> Sample {
    Sample {
        utc_ms: t,
        monotonic_ms: t as u64,
        foreground: Activity::App(r"C:\private\APP.EXE".into()),
        input_idle_ms: Some(0),
    }
}

#[test]
fn recovers_only_committed_time_and_rejects_second_writer() {
    let db = TestDatabase::new();
    let path = db.path();
    let mut engine = Engine::new(300_000);
    let mut store = Store::open(&path, 0).unwrap();
    store.save(&engine.observe(sample(0))).unwrap();
    for time in (1000..=10_000).step_by(1000) {
        store.save(&engine.observe(sample(time))).unwrap();
    }
    assert!(Store::open(&path, 10_000).is_err());
    assert!(engine.observe(sample(11_000)).is_empty());
    drop(store);
    let reopened = Store::open(&path, 11_000).unwrap();
    let rows = reopened.query(0, 12_000).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].duration_ms, 10_000);
    assert_eq!(rows[0].end_reason, Some(EndReason::Interrupted));
    assert_eq!(rows[0].activity, Activity::App("app.exe".into()));
    assert_eq!(read_timeline(&path, 0, 12_000).unwrap(), rows);
}

#[test]
fn retention_clips_completed_interval() {
    let db = TestDatabase::new();
    let mut store = Store::open(&db.path(), 0).unwrap();
    let mut engine = Engine::new(300_000);
    store.save(&engine.observe(sample(0))).unwrap();
    engine.observe(sample(1000));
    store.save(&engine.interrupt(EndReason::Stopped)).unwrap();
    store.prune(RETENTION_MS + 500).unwrap();
    let rows = store.query(0, 2000).unwrap();
    assert_eq!(rows[0].start_ms, 500);
    assert_eq!(rows[0].duration_ms, 500);
    store.prune(RETENTION_MS + 1000).unwrap();
    assert!(store.query(0, 2000).unwrap().is_empty());
}

#[test]
fn retention_cannot_be_undone_by_an_open_session_checkpoint() {
    let db = TestDatabase::new();
    let mut store = Store::open(&db.path(), 0).unwrap();
    let mut engine = Engine::new(300_000);
    store.save(&engine.observe(sample(0))).unwrap();
    engine.observe(sample(1000));
    store.prune(RETENTION_MS + 500).unwrap();
    engine.observe(sample(2000));
    store.save(&engine.interrupt(EndReason::Stopped)).unwrap();
    let rows = store.query(0, 3000).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].start_ms, 500);
    assert_eq!(rows[0].duration_ms, 1500);
}
