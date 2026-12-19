use crate::activity::{Activity, EndReason, Session};
use fs2::FileExt;
use rusqlite::{Connection, OpenFlags, OptionalExtension, params};
use std::error::Error;
use std::fs::{File, OpenOptions};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub type Result<T> = std::result::Result<T, Box<dyn Error>>;
pub const RETENTION_MS: i64 = 30 * 24 * 60 * 60 * 1000;

pub struct Store {
    connection: Connection,
    _writer_lock: File,
    cutoff_ms: i64,
}

impl Store {
    pub fn open(path: &Path, now_ms: i64) -> Result<Self> {
        let mut lock_path = path.as_os_str().to_os_string();
        lock_path.push(".lock");
        let lock = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(PathBuf::from(lock_path))?;
        FileExt::try_lock_exclusive(&lock)?;
        let mut connection = Connection::open(path)?;
        configure(&connection)?;
        migrate(&mut connection, now_ms)?;
        connection.execute(
            "UPDATE activity_sessions SET end_reason = 'interrupted' WHERE end_reason IS NULL",
            [],
        )?;
        let mut store = Self {
            connection,
            _writer_lock: lock,
            cutoff_ms: now_ms.saturating_sub(RETENTION_MS),
        };
        store.prune(now_ms)?;
        Ok(store)
    }

    pub fn save(&mut self, sessions: &[Session]) -> Result<()> {
        if sessions.is_empty() {
            return Ok(());
        }
        let transaction = self.connection.transaction()?;
        for session in sessions {
            if session.end_ms <= self.cutoff_ms {
                continue;
            }
            let start_ms = session.start_ms.max(self.cutoff_ms);
            let duration_ms = if start_ms > session.start_ms {
                let retained = (session.end_ms - start_ms) as u128;
                let original = (session.end_ms - session.start_ms) as u128;
                (u128::from(session.duration_ms) * retained / original) as u64
            } else {
                session.duration_ms
            };
            let (kind, app_id) = match &session.activity {
                Activity::App(name) => {
                    let Activity::App(name) = Activity::from_executable(name) else {
                        return Err("Missing executable basename".into());
                    };
                    let id: Option<i64> = transaction
                        .query_row(
                            "SELECT id FROM applications WHERE executable = ?1",
                            [&name],
                            |row| row.get(0),
                        )
                        .optional()?;
                    let id = match id {
                        Some(id) => id,
                        None => {
                            transaction.execute("INSERT INTO applications(executable, display_name) VALUES (?1, ?1)", [&name])?;
                            transaction.last_insert_rowid()
                        }
                    };
                    ("app", Some(id))
                }
                Activity::Idle => ("idle", None),
                Activity::Unknown => ("unknown", None),
            };
            transaction.execute(
                "INSERT INTO activity_sessions(id, kind, application_id, clock_segment_id,
                  start_ms, end_ms, duration_ms, end_reason) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET start_ms = excluded.start_ms, end_ms = excluded.end_ms,
                  duration_ms = excluded.duration_ms, end_reason = excluded.end_reason",
                params![
                    session.id,
                    kind,
                    app_id,
                    session.clock_segment_id,
                    start_ms,
                    session.end_ms,
                    i64::try_from(duration_ms)?,
                    session.end_reason.map(EndReason::as_str)
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    pub fn prune(&mut self, now_ms: i64) -> Result<()> {
        let cutoff = now_ms.saturating_sub(RETENTION_MS);
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM activity_sessions WHERE end_ms <= ?1", [cutoff])?;
        transaction.execute(
            "UPDATE activity_sessions SET
               duration_ms = CAST(duration_ms * 1.0 * (end_ms - ?1) / (end_ms - start_ms) AS INTEGER),
               start_ms = ?1
             WHERE start_ms < ?1 AND end_ms > ?1", [cutoff],
        )?;
        transaction.execute(
            "DELETE FROM applications WHERE NOT EXISTS (
                SELECT 1 FROM activity_sessions WHERE application_id = applications.id)",
            [],
        )?;
        transaction.commit()?;
        self.cutoff_ms = cutoff;
        Ok(())
    }

    pub fn query(&self, from_ms: i64, to_ms: i64) -> Result<Vec<Session>> {
        query_sessions(&self.connection, from_ms, to_ms)
    }
}

pub fn read_timeline(path: &Path, from_ms: i64, to_ms: i64) -> Result<Vec<Session>> {
    let connection = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    configure(&connection)?;
    query_sessions(&connection, from_ms, to_ms)
}

fn configure(connection: &Connection) -> Result<()> {
    connection.busy_timeout(Duration::from_secs(2))?;
    connection.pragma_update(None, "foreign_keys", true)?;
    Ok(())
}

fn migrate(connection: &mut Connection, now_ms: i64) -> Result<()> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version > 1 {
        return Err(format!("Unsupported database schema version {version}").into());
    }
    if version == 0 {
        apply_migration(
            connection,
            1,
            include_str!("../migrations/0001_initial.sql"),
            now_ms,
        )?;
    }
    Ok(())
}

fn apply_migration(
    connection: &mut Connection,
    version: i64,
    sql: &str,
    now_ms: i64,
) -> Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute_batch(sql)?;
    transaction.execute(
        "INSERT INTO schema_migrations VALUES (?1, ?2)",
        params![version, now_ms],
    )?;
    transaction.pragma_update(None, "user_version", version)?;
    transaction.commit()?;
    Ok(())
}

fn query_sessions(connection: &Connection, from_ms: i64, to_ms: i64) -> Result<Vec<Session>> {
    if from_ms >= to_ms {
        return Err("Timeline start must precede end".into());
    }
    let mut statement = connection.prepare(
        "SELECT s.id, s.kind, a.executable, s.clock_segment_id, s.start_ms, s.end_ms,
                s.duration_ms, s.end_reason
         FROM activity_sessions s LEFT JOIN applications a ON a.id = s.application_id
         WHERE s.start_ms < ?2 AND s.end_ms > ?1
         ORDER BY s.start_ms, s.end_ms, s.id",
    )?;
    let rows = statement.query_map(params![from_ms, to_ms], |row| {
        let kind: String = row.get(1)?;
        let activity = match kind.as_str() {
            "app" => Activity::App(row.get(2)?),
            "idle" => Activity::Idle,
            _ => Activity::Unknown,
        };
        let reason: Option<String> = row.get(7)?;
        Ok(Session {
            id: row.get(0)?,
            activity,
            clock_segment_id: row.get(3)?,
            start_ms: row.get(4)?,
            end_ms: row.get(5)?,
            duration_ms: row.get(6)?,
            end_reason: reason.as_deref().and_then(EndReason::parse),
        })
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_rolls_back() {
        let mut connection = Connection::open_in_memory().unwrap();
        migrate(&mut connection, 1).unwrap();
        assert!(
            apply_migration(
                &mut connection,
                2,
                "CREATE TABLE temporary_table (id INTEGER); INVALID SQL;",
                2
            )
            .is_err()
        );
        let version: i64 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .unwrap();
        assert_eq!(version, 1);
        let count: i64 = connection
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE name = 'temporary_table'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
}
