---
title: Sentinel Phase 0 repository assessment and architecture
created: 2026-12-18
updated: 2026-12-18
type: architecture
status: proposed
tags: [windows, architecture, privacy]
related: [../features/phase-1-windows-tracker.md, ../decisions/ADR-001-windows-process-and-browser-transport.md]
---

# Phase 0 repository assessment and architecture

## Repository and environment

`main` tracked `origin/main` and the worktree was clean before review. The initial commit contains `AGENTS.md`, a license, Git attributes, Obsidian settings, and project memory. There is no README, Claude-specific guidance, source, build configuration, dependency manifest, database schema, CI, or test suite.

The host is arm64 macOS with Node 25.6.1, npm 11.9.0, pnpm 11.25.0, Git 2.50.1, and the SQLite 3.51.0 CLI. Rustup, Rust, and Cargo were absent from PATH. Verify dependency compatibility and native behavior on Windows. The host SQLite CLI does not establish the version Sentinel will ship.

## Stack and runtime

- **Phase 1.** Stable Rust, Microsoft’s `windows` bindings, and `rusqlite` with bundled SQLite. Target Windows 11 x64 with MSVC first. Pin Rust and dependencies after the Windows compile and SQLite runtime smoke test. Portable logic and persistence tests can also run on development hosts with Rust. [Rust on Windows](https://learn.microsoft.com/en-us/windows/dev-environment/rust/setup), [Rust for Windows](https://github.com/microsoft/windows-rs), [rusqlite](https://github.com/rusqlite/rusqlite)
- **Phase 2.** Tauri 2, React, TypeScript, and Vite. Verify MSVC and WebView2, and choose a supported Node LTS that satisfies the selected Vite version when introducing frontend dependencies. [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/), [Tauri Vite guide](https://v2.tauri.app/start/frontend/vite/), [Vite requirements](https://vite.dev/guide/), [Node releases](https://nodejs.org/en/about/previous-releases)
- **Phase 3.** TypeScript, Chrome Manifest V3, and a versioned JSON contract validated on both ends. [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging)

**Use one unelevated process in the signed-in user’s session.** In Phase 1 a visible console runs the tracker. In Phase 2 the Tauri Rust process hosts the same worker and owns database writes. Closing the dashboard leaves the tray and tracker running. Explicit Quit stops tracking and closes the database. The dashboard calls typed Tauri commands using local assets and window-scoped capabilities. Verify window-close behavior and measure background memory on Windows. A separate user-session process could survive a Tauri crash, but adds lifecycle management and IPC. Revisit when crash isolation or measured resource use warrants it. Windows services run in Session 0 and would still need an interactive user-session component. [Tauri tray](https://v2.tauri.app/learn/system-tray/), [Tauri capabilities](https://v2.tauri.app/security/capabilities/), [Microsoft interactive services](https://learn.microsoft.com/en-us/windows/win32/services/interactive-services)

`Win32 → normalized app/idle/unknown samples → aggregator → SQLite → typed queries → console or dashboard`

A fresh browser event can refine a matching foreground browser interval. Desktop foreground and idle state are authoritative. Stale, ambiguous, or disconnected browser activity leaves the generic browser identity in place. Each interval has one activity. ProductivityOS later exchanges task context and user-approved summaries through a versioned outbound adapter with an idempotent outbox. Use a mock until the real API is available.

## Browser communication

| Transport | Benefits | Costs |
| --- | --- | --- |
| Loopback HTTP | Common tooling and a direct path to the engine | Adds a listener, port lifecycle, and request authentication. Needs pairing credentials and explicit origin and host validation. |
| Chrome native messaging | Chrome limits access to registered extension IDs and launches a host over standard streams | Requires a host executable, stable extension ID, per-user registration, and reconnect handling. |

**Recommend native messaging.** The browser launches an allowlisted bridge registered per user. The bridge validates the Chrome-supplied origin and uses a local named pipe restricted to the interactive logon SID with remote clients rejected. Use bounded typed messages, protocol negotiation, source and event IDs for deduplication, stale-event rejection, and reconnect backoff. Same-logon native code remains inside the user trust boundary. [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging), [Chrome worker lifecycle](https://developer.chrome.com/docs/extensions/develop/concepts/service-workers/lifecycle), [Windows pipe permissions](https://learn.microsoft.com/en-us/windows/win32/ipc/named-pipe-security-and-access-rights)

Start with Chrome and user-granted site scope. The temporary `activeTab` grant follows a user action. Continuous visibility across sites requires broader permissions. Disable incognito collection by default and reduce URLs to domain and supported page type before persistence. Test in-page navigation independently of network-request blocking. [Chrome Tabs API](https://developer.chrome.com/docs/extensions/reference/api/tabs), [Chrome declarativeNetRequest](https://developer.chrome.com/docs/extensions/reference/api/declarativeNetRequest)

## SQLite model

| Phase | Entities |
| --- | --- |
| 1 | `schema_migrations`, `settings`, `applications`, `activity_sessions`. Sessions have a stable ID, kind, optional application FK, clock segment ID, UTC bounds, confirmed duration, and end reason. Applications have a normalized executable identity and display name. |
| 2 | `activity_categories` and `classification_rules` for known-app defaults and user corrections. |
| 3 | `domains` and extensions to activity and classification for site and page type. |
| 4–5 | `productivity_modes`, `policy_rules`, `focus_sessions`, and `distraction_events`. |
| 6 | `external_project_references`, `external_task_references`, `integrations`, and `sync_queue`. |

Keep observations in memory. Store aggregates in local app data with foreign keys and a time-range index. One writer owns migrations and retention. Start with SQLite’s rollback journal and short transactions. Revisit WAL when concurrent reads warrant it. Report open or migration failures and preserve existing files for recovery. Use UTC bounds for queries, monotonic elapsed time for duration, and timezone-aware local-day boundaries in the dashboard. [SQLite journaling](https://www.sqlite.org/wal.html)

## Threat model and limits

| Boundary | Risk and handling |
| --- | --- |
| Windows observation | Null or stale window handles and denied process queries produce unknown activity. Use limited query rights. Use session and power notifications alongside polling. [Foreground window](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getforegroundwindow), [Process query](https://learn.microsoft.com/en-us/windows/win32/api/winbase/nf-winbase-queryfullprocessimagenamew), [Session changes](https://learn.microsoft.com/en-us/windows/win32/termserv/wm-wtssession-change), [Power events](https://learn.microsoft.com/en-us/windows/win32/power/wm-powerbroadcast) |
| Games and anti-cheat | Use foreground identity and read-only process metadata. Treat access denial as degraded detection. Verify ordinary full-screen behavior on Windows. Anti-cheat compatibility remains game-specific. |
| Local storage and diagnostics | Persist executable identity and intervals. Exclude full paths, window titles, URLs, raw samples, and input contents. Use per-user filesystem permissions. Database encryption is outside Phase 1. |
| Renderer and browser | Treat payloads as untrusted. Restrict commands, schemas, sizes, and rates. Keep web content outside the privileged renderer and limit the bridge to observation and status. |
| Future enforcement | Start with browser rules and desktop warnings. Consider graceful close for recognized nonessential apps. Protect security, accessibility, and essential apps. Keep an emergency override. User-level enforcement remains bypassable. |

## Delivery and approval

Phase 1 delivers the tracker and console harness. Phase 2 adds the tray, Today view, pause, startup preference, deletion, and basic category correction for the app-only MVP. Phases 3–5 add Chrome activity, focus modes, and safe enforcement. Phases 6–8 add optional ProductivityOS integration, expanded analytics, and opt-in intelligence.

Approve the runtime and Phase 1 scope before implementation. Phase 1 sign-off requires an interactive Windows 11 x64 session. Proposed defaults are one-second foreground sampling, a five-minute input-idle threshold, and 30-day aggregate retention. Browser permission scope and release packaging can be decided in their own milestones.
