# Phase 1 Windows verification

Run the locked formatting, check, lint, test and release-build commands from the Phase 1 plan. On a standard Windows 11 x64 desktop, start the tracker visibly with a shortened idle threshold:

```powershell
cargo run --locked -p sentinel-tracker -- track --idle-seconds 10
```

- Switch between two foreground apps and leave a third in the background.
- Wait 10 seconds without input, resume typing, lock and unlock the desktop, then suspend and resume.
- Stop with Ctrl+C. Query the timeline and inspect gaps, switch boundaries, and normalized app identities.
- Repeat with forced process termination and restart. Confirm the last committed boundary is retained and the timeline has no duplicate session IDs.
- Attempt concurrent tracking and confirm the second writer is rejected.
- For a 30-minute baseline, record CPU, working set, database growth, checkpoint cadence and transition writes.

Record actual results in the session log before signing off Phase 1.

