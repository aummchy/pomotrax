# Pomotrax

An open-source Pomodoro timer for Windows 11, implemented in Rust with GPUI.
Pomotrax supports configurable focus and break periods, daily tasks, and local
session history.

## Screenshot

![Pomotrax full timer view](assets/screenshots/timer.jpg)

## Features

### Timer

- Start, pause, reset, and skip work and break periods.
- Configure work, short-break, and long-break durations and the number of
  completed work periods before a long break.
- Select a duration preset or adjust the current period.
- Enable automatic transitions between periods.
- Switch between Full, Small, and Tiny views. The timer continues running
  when the window is hidden in the system tray.

### Tasks and history

The Todo screen stores tasks and notes by date. The timer can associate a
focus session with a task and an optional session note. Completing a session
does not change the task's completion status.

History groups tasks by date and preserves their Todo order. Each task shows
its status, completion time when available, and accumulated focus time.
Expand a task to view its linked sessions. Session notes can be edited in
History, and records can be exported as Markdown.

### Windows integration

Pomotrax supports always-on-top modes, taskbar progress, system tray controls,
and end-of-period notifications. Alerts can use a built-in sound or a custom
WAV file.

### Appearance

Settings include light and dark themes, background selection, and controls
for showing duration presets and adjustment buttons on the timer.

## Performance

The following medians come from three clean release launches on Windows 11
on 2027-01-01. Memory was measured five seconds after launch, summing all
processes belonging to each application.

| Application | Working set | Private memory |
| --- | ---: | ---: |
| Pomotrax | 91.6 MB | 74.4 MB |
| Pomatez 1.11.0 | 472.2 MB | 261.1 MB |

Measurements apply to the tested builds and machine. Windows can trim the
working set when Pomotrax is hidden in the tray.

## Build and Run

### Requirements

- Windows 11
- Rust with the MSVC toolchain
- Visual Studio C++ Build Tools
- Windows SDK

Run from the repository root

```powershell
cargo run --release
```

To compile without launching the application

```powershell
cargo build --release
```

The release executable is written to `target\release\pomotrax.exe`.
Run the test suite with `cargo test`.

## Keyboard Shortcuts

These shortcuts apply while the Pomotrax window is active. Text editors
handle their own input while editing.

| Shortcut | Action |
| --- | --- |
| Space | Start or pause |
| S | Skip period |
| R | Reset timer |
| Ctrl+M | Toggle Full and Small views |
| Esc | Cancel editing or return to the timer |

## Data Storage

Application data is stored under `%APPDATA%\Pomotrax\`.

| File | Purpose |
| --- | --- |
| `settings.md` | Application preferences |
| `daily/YYYY-MM-DD.md` | Daily tasks and notes |
| `pomotrax.db` | SQLite session records and recovery checkpoints |

The History screen exports session and task records to a Markdown file.
Legacy `history.md` records are imported once and the original file is
preserved.

## License

Apache-2.0.
