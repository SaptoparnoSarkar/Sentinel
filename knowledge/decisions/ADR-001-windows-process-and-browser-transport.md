---
title: ADR-001 Windows process and browser transport
created: 2026-12-18
updated: 2026-12-19
type: decision
status: accepted
tags: [windows, tauri, ipc]
related: [../architecture/phase-0-proposal.md]
---

# ADR-001 Windows process and browser transport

**Status** — Accepted on 2026-12-19. Phase 1 console implemented; Tauri and browser transport remain later milestones.

**Context** — Foreground and idle observation need the interactive session. Closing the dashboard must leave the tracker running. Chrome activity needs a restricted native boundary.

**Decision** — Host the tracker in an unelevated per-user console in Phase 1 and in the Tauri process in Phase 2. Use Chrome native messaging with a thin per-user bridge and a restricted local named pipe in Phase 3.

**Trade-offs** — A separate tracker process adds crash isolation and makes UI restarts independent, with added lifecycle and IPC costs. A Windows service would require an interactive agent alongside it. Loopback HTTP simplifies local development but adds a listener and pairing surface. Native messaging adds browser-specific installation and extension ID lifecycle.

**Verification** — Official APIs reviewed in [Phase 0](../architecture/phase-0-proposal.md). Confirm tracker behavior in an interactive Windows session. Verify tray lifetime in Phase 2 and host registration, validation, and reconnect behavior in Phase 3.
