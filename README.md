# Pinboard

Lightweight native Windows desktop widgets studio built with Rust, `egui`, `glow`, and `sysinfo`.

## Built-in Widgets

- **Clock & Day Progress**: Crisp monospace clock (`24h` / `12h`), date, weekday, and day progress bar.
- **System Monitor**: Live CPU %, RAM used/total, and smooth 48-point sparkline graph.
- **Network Speed**: Real-time download/upload rates, session totals, and traffic sparkline.
- **Quick Notes**: Auto-saved scratchpad sticky note with atomic JSON persistence.
- **Focus Timer (Pomodoro)**: `25m` / `5m` / `15m` modes with progress bar and start/pause/reset.
- **Daily Checklist**: Interactive checkboxes, add/delete tasks, and completion counter.
- **Quick Launch Dock**: 1-click launcher for apps, folders, and URLs via `ShellExecuteW` (customizable).
- **System & Drives**: Hostname, OS version, CPU core count, live uptime, and disk usage bars.

## Features

- Single native `glow` context (~15 MB RAM total, zero WebView2 bloat).
- Free-form draggable widgets with optional `16px` snap-to-grid and **Lock Layout**.
- **Accent themes** (`Emerald`, `Teal`, `Sky`, `Amber`, `Rose`) and adjustable card opacity.
- **Native system tray** (`Open Pinboard`, `Lock Widget Layout`, `Reset Default Layout`, `Quit Pinboard`), close-to-tray, and optional **Launch with Windows**.
- Single-instance mutex (`Local\Pinboard_SingleInstance_v1`), persisted window geometry/maximize state, and `Ctrl +/-/0/Wheel` zoom.
- Offline-bundled `Instrument Sans` and `Geist Mono` fonts.

## Build from Source

```powershell
cargo test
cargo build --release
```

The release binary is output to `target/release/pinboard.exe`.
