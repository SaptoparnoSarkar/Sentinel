---
title: Phase 1 local Windows activity tracker
created: 2026-12-18
updated: 2026-12-19
type: milestone
status: in-progress
tags: [windows, tracker, sqlite]
related: [../architecture/phase-0-proposal.md]
---

# Phase 1 local Windows activity tracker

Deliver a visible, explicitly started Windows console harness, foreground and input-idle observation, normalized sessions, SQLite persistence, a typed time-range query, and minimal diagnostics. Tray, dashboard, categories, browser tracking, focus policies, enforcement, cloud sync, and AI are later milestones.

## Reviewable increments

1. **Scaffold and prove the build.** Pin Rust and lock dependencies after compiling the Windows bindings and bundled SQLite on Windows 11 x64. Add a Windows CI workflow for compile and automated checks. Keep the interactive Windows run as a separate release gate.
2. **Implement the platform-independent engine and store.** Inject clock and sample inputs. Add the migration, typed query, checkpoint/recovery behavior, and synthetic scenario tests.
3. **Connect the Windows adapter and console.** Use foreground HWND → PID → query-only executable lookup. Retain only a normalized executable basename. Use session-scoped `GetLastInputInfo` and register a top-level window for user-session and power notifications. Report current state, last successful observation, database health, size and recent error counts in the console. [Foreground window](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow), [Window PID](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowthreadprocessid), [Idle API](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getlastinputinfo), [Session notifications](https://learn.microsoft.com/en-us/windows/win32/api/wtsapi32/nf-wtsapi32-wtsregistersessionnotification)
4. **Verify on Windows.** Use the manual scenarios below, record a baseline, and check acceptance before moving to Phase 2.

### Session defaults

Poll once per second and coalesce adjacent samples with the same normalized identity or state. Keep observed brief app switches. A switch entirely between polls may be missed. Derive idle entry from the observed input age, with a five-minute default and no backdating before the start of continuous evidence. Handle wrapping and irregular input ticks conservatively. Input-idle can include passive activity such as watching a video. Mark inaccessible foreground activity unknown. Lock, suspend, explicit stop, and long observation gaps end a session and leave unsampled time unallocated. Compare UTC and monotonic deltas for clock jumps. On discontinuity, start a new clock segment and keep elapsed duration independent of changes to wall time.

Commit on transitions and planned checkpoints every 10 seconds during an open session. Persist a stable session ID and confirmed end in the same transaction. Reopen with the prior session ending at its last committed boundary. Under normal checkpoint cadence and healthy storage, a crash can lose up to one checkpoint interval of uncommitted time. Prune aggregates beyond 30 days at startup and periodically, clipping an interval that straddles the cutoff. Use one writer at a time, including across two console launches on the same database.

## Acceptance criteria

| Area | Pass condition |
| --- | --- |
| Foreground | On Windows 11 x64 as a standard user, switch between two apps on one or multiple monitors. During steady one-second sampling, the next successful poll detects each switch. A third app running in the background accrues zero active time. No stable foreground or denied access is recorded as unknown. |
| Idle | Unit tests verify threshold entry, input resumption, tick wraparound, irregular timestamps, and sample gaps. Windows verification observes idle and resumed activity with a shortened test threshold, and confirms lock/unlock and sleep/resume leave no active session spanning the gap. |
| Aggregation | Synthetic timelines verify contiguous compatible samples coalesce, distinct sampled switches stay visible, repeated samples do not inflate durations, and clock changes never produce negative durations or credit unsampled time. |
| SQLite and query | A fresh database migrates and reopens with unchanged rows. A later failed migration rolls back and preserves earlier data. A time-range query returns the expected intersecting sessions in stable order. Retention removes expired history and trims the overlapping interval. Forced process exit and restart preserve the latest committed boundary without duplicate sessions, while a second writer is rejected. |
| Privacy and diagnostics | Tests and Windows inspection show stored metadata and diagnostics omit titles, full executable paths, input contents, and raw samples. The console visibly reports collection and can stop it. Tracker operation requires no admin access, account, outbound service, or listening network socket. |
| Build and performance | Formatting, type checking, linting, tests, and release build pass on Windows x64. Capture CPU, working set, and database growth for a 30-minute Windows run containing a steady app interval and app switches. Provisional checkpoint budget is at most six periodic writes per minute during steady activity, with transition writes counted separately. Record results as a baseline, not a performance claim. |

## Proposed files

- Root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `.gitignore`, `README.md`, and `CLAUDE.md` pointing to shared project guidance.
- `crates/sentinel-core/Cargo.toml`, `src/lib.rs`, `src/activity.rs`, `src/store.rs`, `migrations/0001_initial.sql`, and `tests/storage.rs` under that crate.
- `apps/tracker/Cargo.toml`, `src/main.rs`, and `src/windows.rs` under the tracker app.
- `.github/workflows/windows.yml` and `docs/windows-verification.md`.
- When needed in later phases, `apps/desktop/`, `apps/browser-extension/`, `apps/native-messaging-host/`, and `packages/shared-contracts/`. Add integration code when the adapter has a real caller.

## Development and verification commands

On Windows use Git, Rustup, MSVC C++ Build Tools, and the Windows SDK. Add WebView2 and supported Node LTS with the desktop shell. Run the following after the Phase 1 scaffold and lockfile exist. The console subcommands are proposed interfaces.

```powershell
rustup show
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo run --locked -p sentinel-tracker -- track
cargo run --locked -p sentinel-tracker -- timeline
```

In Phase 2, add project scripts for frontend lint, type checks, and tests, then run the Tauri dev session and installer build on Windows. Phase 3 adds Chrome’s unpacked-extension checks. Include a physical Windows test where needed for full-screen games, anti-cheat, sleep states, or tray behavior.
