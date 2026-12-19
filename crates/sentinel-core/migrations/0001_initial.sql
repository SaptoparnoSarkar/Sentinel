CREATE TABLE schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at_ms INTEGER NOT NULL
);
CREATE TABLE settings (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
CREATE TABLE applications (
    id INTEGER PRIMARY KEY,
    executable TEXT NOT NULL UNIQUE,
    display_name TEXT NOT NULL
);
CREATE TABLE activity_sessions (
    id TEXT PRIMARY KEY,
    kind TEXT NOT NULL CHECK (kind IN ('app', 'idle', 'unknown')),
    application_id INTEGER REFERENCES applications(id),
    clock_segment_id TEXT NOT NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    duration_ms INTEGER NOT NULL CHECK (duration_ms >= 0),
    end_reason TEXT CHECK (end_reason IN (
        'switched', 'idle', 'resumed', 'gap', 'clock_change',
        'locked', 'suspended', 'stopped', 'interrupted'
    )),
    CHECK (end_ms >= start_ms),
    CHECK ((kind = 'app') = (application_id IS NOT NULL))
);
CREATE INDEX activity_sessions_time ON activity_sessions(start_ms, end_ms);

