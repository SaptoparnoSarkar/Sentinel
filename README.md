# Sentinel

Local Windows activity tracker. Phase 1 is a visible console application and SQLite core.

See [Phase 1 plan](knowledge/features/phase-1-windows-tracker.md) and [Windows verification](docs/windows-verification.md).

## Run on Windows 11 x64

Install Rustup and Visual Studio 2022 Build Tools with Desktop development with C++ and the Windows SDK.

```powershell
cargo test --workspace --locked
cargo run --locked -p sentinel-tracker -- track
cargo run --locked -p sentinel-tracker -- timeline
```

The tracker starts only when requested. Ctrl+C stops it. Activity is stored locally under LocalAppData\Sentinel\activity.db. The default input-idle threshold is five minutes. The timeline shows the past 24 hours by default and accepts optional UTC Unix-millisecond start and end arguments.

