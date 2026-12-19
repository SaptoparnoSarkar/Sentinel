---
title: Phase 1 implementation and Windows tooling
created: 2026-12-19
updated: 2026-12-19
type: session
status: in-progress
tags: [phase-1, windows, rust, sqlite, codex]
related: [../features/phase-1-windows-tracker.md, ../decisions/ADR-001-windows-process-and-browser-transport.md]
---

# 2026-12-19 — Phase 1 implementation

The user approved starting Phase 1. Codex installed Rustup and the Visual Studio 2022 C++ Build Tools with the Windows SDK. Verified Rust/Cargo 1.100.1, MSVC 14.44.35207 and SDK 10.0.26100.0; the host is Windows x64.

## Implemented

- [Workspace manifest](../../Cargo.toml), [toolchain pin](../../rust-toolchain.toml) and Cargo lockfile.
- [Portable activity engine](../../crates/sentinel-core/src/activity.rs) with injected UTC/monotonic sample timestamps, app normalization, idle transitions, gap and clock boundary handling, stable session IDs and ten-second checkpoints.
- [SQLite store](../../crates/sentinel-core/src/store.rs) and [initial migration](../../crates/sentinel-core/migrations/0001_initial.sql) using bundled SQLite, atomic batches, writer locking, recovery, typed time-range queries and 30-day retention. Retention applies to open sessions and subsequent checkpoints.
- [Windows adapter and console](../../apps/tracker/src/windows.rs), using Microsoft windows-sys bindings with query-only process handles, input ticks, hidden top-level window notifications for lock/power, console stop handling and basic diagnostics. The database remains per-user and tracking starts explicitly.
- [Windows CI](../../.github/workflows/windows.yml), [verification guide](../../docs/windows-verification.md) and [README](../../README.md).

## Verification

Passed locally on Windows x64: cargo fmt --all -- --check, cargo check --workspace --all-targets --locked, cargo clippy --workspace --all-targets --locked -- -D warnings, cargo test --workspace --locked (10 tests), and cargo build --workspace --release --locked. The help command executed. A 13-second release tracker smoke test in a temporary LocalAppData path reported successful foreground and idle observations, zero observation errors, a 36,864-byte database, and retrieved committed intervals through the timeline command. The test process was terminated intentionally. No personal activity identity is retained in this log.

The automated recovery test covers a reopened database at its committed boundary and rejects a second writer. Full interactive verification, including graceful stop, lock and suspend, multi-app switches, end-to-end forced exit/restart, and the 30-minute performance baseline, is pending. CI configuration exists but has not run remotely.
