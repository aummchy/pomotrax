# Pomotrax

A small focus timer for Windows 11. It is based on the Pomodoro technique:
work for a set time, then take a break.

Pomotrax is written in Rust with GPUI. The goal is a timer that starts fast
and uses little memory.

## What it does now

- Work period (30 min by default), short break (1 min), and long break
  (15 min after 4 work periods).
- Start, pause, and skip.
- The next period starts by itself. A setting can turn this off.
- A settings screen to change the lengths, the long break count, and the
  switches for auto-start, always on top, and light or dark theme.
- A progress ring around the time, phase colors, and dots for work periods.
- One small window (380x440) that stays on top by default.
- At the end of a period, a sound plays and a Windows notification shows.

- System tray icon: close (`X`) hides to tray while the timer keeps running;
  tray menu has Start/Pause, Skip, Show, and Exit.

Planned: local `.md` data files, Markdown export, compact view, presets, and
in-app shortcuts.

## How to run

You need:

- Windows 11
- Rust with the MSVC toolchain (https://rustup.rs)
- Visual Studio Build Tools with the C++ tools, and a Windows 10 or 11 SDK
  (https://gpui.rs/docs/platforms/windows)

Then open a terminal in the project folder and run:

```
cargo run --release
```

The first build can take a few minutes. To build without running:

```
cargo build --release
```

The `.exe` is in `target\release\pomotrax.exe`.

## Tests

```
cargo test
```

## Status

Work in progress. The timer core, settings, themes, tray icon, and
end-of-period alert work. Storage, export, compact view, and polish come
next.

## License

Apache-2.0.
