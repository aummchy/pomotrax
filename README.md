# Pomotrax

A small, fast, low-RAM focus timer for Windows 11, based on the Pomodoro
technique. Written in Rust with GPUI.

## What it does

- **Timer core:** Work period (30 min by default), short break (1 min), and
  long break (15 min after 4 work periods). Start, pause, reset, skip, and
  optional auto-start of the next period.
- **Fast adjustments:** Quick presets (`25/5`, `30/1`, `50/10`), `−5m`/`−1m`/
  `+1m`/`+5m` nudges, finish-time forecast (`Ends at HH:MM`), and click-to-type
  minutes on the clock or in Settings.
- **Views:** Borderless Full view (`560×700`) and Compact Mini view
  (`286×76`) with phase accent colors, progress ring, cycle dots, and
  Windows taskbar progress.
- **Tasks & daily notes:** Quick To-Do list on the timer screen (`todos.md`)
  plus a Daily Todo & Notes view (`daily/YYYY-MM-DD.md`).
- **Local Markdown data & export:** `settings.md`, `history.md`, `todos.md`,
  and `daily/YYYY-MM-DD.md` in `%APPDATA%\Pomotrax\`, plus Markdown export via
  the Windows Save dialog.
- **Alerts:** Built-in Chime, synthesized Bell/Pulse, or custom `.wav` file,
  paired with a Windows toast notification.
- **Themes & tray:** Dark, Light, Frost, Frost Light (Mica frosted glass), and
  Slate themes, selected in Settings → Appearance. Closing (`×`) hides to the
  system tray and trims RAM while the timer keeps running; tray menu has
  Start/Pause, Skip, Show window, and Exit.
- **Shortcuts:** `Space` (start/pause), `S` (skip), `R` (reset), `Ctrl+M`
  (mini/full), `Esc` (back), and an optional `Ctrl+Alt+Space` global hotkey.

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

To build without running:

```
cargo build --release
```

The `.exe` is in `target\release\pomotrax.exe`.

## RAM test

Measured on this PC on 2027-01-01. Each app: 3 clean launches, 5 s after
launch, all processes added up.

| App | Processes | Working Set | Private memory |
|---|---|---|---|
| Pomatez (Electron) | 5 | 472.2 MB | 261.1 MB |
| Pomotrax | 1 | 91.6 MB | 74.4 MB |

Pomotrax uses about one fifth of the RAM that an Electron-based timer uses.

## Tests

```
cargo test
```

## Status

Active development. The timer core, Full and Mini views, themes, system tray,
taskbar progress, alerts, local `.md` storage, daily todos/notes, history
export, and shortcuts are implemented.

## License

Apache-2.0.
