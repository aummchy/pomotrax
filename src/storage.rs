//! Local Markdown storage for settings and history in %APPDATA%\Pomotrax\.

use std::fs;
use std::path::PathBuf;

use crate::theme::{Background, ThemeMode};
use crate::timer::{
    DEFAULT_LONG_BREAK_AFTER, DEFAULT_LONG_BREAK_SECS, DEFAULT_SHORT_BREAK_SECS, DEFAULT_WORK_SECS,
    TimerConfig,
};

#[repr(C)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(system_time: *mut SystemTime);
}

#[cfg(test)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DailyEntry {
    Todo {
        id: String,
        text: String,
        done: bool,
        done_at: Option<String>,
    },
    Note(String),
}

impl DailyEntry {
    pub fn text(&self) -> &str {
        match self {
            DailyEntry::Todo { text, .. } | DailyEntry::Note(text) => text,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundKind {
    Chime,
    Bell,
    Pulse,
    Custom,
}

impl SoundKind {
    pub fn as_str(self) -> &'static str {
        match self {
            SoundKind::Chime => "chime",
            SoundKind::Bell => "bell",
            SoundKind::Pulse => "pulse",
            SoundKind::Custom => "custom",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "chime" => Some(SoundKind::Chime),
            "bell" => Some(SoundKind::Bell),
            "pulse" => Some(SoundKind::Pulse),
            "custom" => Some(SoundKind::Custom),
            _ => None,
        }
    }
}

/// Which window modes stay on top of other windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnTopMode {
    All,
    /// Stay on top only in Small and Tiny, not in the main (Full) window.
    CompactOnly,
}

impl OnTopMode {
    pub fn as_str(self) -> &'static str {
        match self {
            OnTopMode::All => "all",
            OnTopMode::CompactOnly => "compact",
        }
    }

    pub fn from_str(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "all" => Some(OnTopMode::All),
            "compact" => Some(OnTopMode::CompactOnly),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppSettings {
    pub config: TimerConfig,
    pub on_top: OnTopMode,
    pub background: Background,
    pub sound_enabled: bool,
    pub sound_kind: SoundKind,
    pub custom_sound_path: String,
    pub global_hotkey: bool,
    pub theme: ThemeMode,
    pub show_presets: bool,
    pub show_nudges: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            config: TimerConfig::default(),
            on_top: OnTopMode::All,
            background: Background::Dots,
            sound_enabled: true,
            sound_kind: SoundKind::Chime,
            custom_sound_path: String::new(),
            global_hotkey: false,
            theme: ThemeMode::Frost,
            show_presets: false,
            show_nudges: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryEntry {
    pub date: String,
    pub time: String,
    pub phase: String,
    pub minutes: u64,
    pub label: Option<String>,
}

pub fn data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|dir| PathBuf::from(dir).join("Pomotrax"))
}

pub fn settings_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("settings.md"))
}

pub fn history_path() -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("history.md"))
}

#[cfg(test)]
fn parse_todos(text: &str) -> Vec<TodoItem> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim();
            if let Some(rest) = line.strip_prefix("- [ ] ") {
                let text = rest.trim();
                (!text.is_empty()).then(|| TodoItem {
                    text: text.to_string(),
                    done: false,
                })
            } else if let Some(rest) = line
                .strip_prefix("- [x] ")
                .or_else(|| line.strip_prefix("- [X] "))
            {
                let text = rest.trim();
                (!text.is_empty()).then(|| TodoItem {
                    text: text.to_string(),
                    done: true,
                })
            } else {
                None
            }
        })
        .collect()
}

#[cfg(test)]
fn format_todos(items: &[TodoItem]) -> String {
    let mut out = String::from("# Pomotrax todos\n\n");
    for item in items {
        let mark = if item.done { "x" } else { " " };
        out.push_str(&format!("- [{mark}] {}\n", item.text.trim()));
    }
    out
}

pub fn today_date() -> String {
    local_date_time().0
}

pub fn current_hhmm() -> String {
    local_date_time().1
}

/// Shift a `YYYY-MM-DD` date string by `days` (positive or negative).
pub fn shift_date(date: &str, days: i32) -> String {
    let parts: Vec<&str> = date.split('-').collect();
    if parts.len() != 3 {
        return date.to_string();
    }
    let (Ok(y), Ok(m), Ok(d)) = (
        parts[0].parse::<i32>(),
        parts[1].parse::<u32>(),
        parts[2].parse::<u32>(),
    ) else {
        return date.to_string();
    };
    let z = days_from_civil(y, m, d) + days as i64;
    let (ny, nm, nd) = civil_from_days(z);
    format!("{ny:04}-{nm:02}-{nd:02}")
}

fn days_from_civil(y: i32, m: u32, d: u32) -> i64 {
    let y = y as i64 - if m <= 2 { 1 } else { 0 };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let m = m as i64;
    let doy = (153 * (m + if m > 2 { -3 } else { 9 }) + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = mp + if mp < 10 { 3 } else { -9 };
    let y = y + if m <= 2 { 1 } else { 0 };
    (y as i32, m as u32, d as u32)
}

pub fn daily_path(date: &str) -> Option<PathBuf> {
    data_dir().map(|dir| dir.join("daily").join(format!("{date}.md")))
}

pub fn load_daily(date: &str) -> Vec<DailyEntry> {
    let Some(path) = daily_path(date) else {
        return Vec::new();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut entries = parse_daily(&text);
    for (index, entry) in entries.iter_mut().enumerate() {
        if let DailyEntry::Todo { id, .. } = entry {
            if id.is_empty() { *id = format!("{date}-{index}"); }
        }
    }
    entries
}

pub fn save_daily(date: &str, items: &[DailyEntry]) {
    let Some(path) = daily_path(date) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, format_daily(date, items));
}

fn parse_daily(text: &str) -> Vec<DailyEntry> {
    text.lines()
        .filter_map(|raw| {
            let line = raw.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            if let Some(rest) = line.strip_prefix("- [ ] ") {
                let (text, id) = split_task_id(rest.trim());
                return (!text.is_empty()).then(|| DailyEntry::Todo {
                    id,
                    text: text.to_string(),
                    done: false,
                    done_at: None,
                });
            }
            if let Some(rest) = line
                .strip_prefix("- [x] ")
                .or_else(|| line.strip_prefix("- [X] "))
            {
                let (rest, id) = split_task_id(rest.trim());
                let (task_text, done_at) = split_done_timestamp(rest);
                return (!task_text.is_empty()).then(|| DailyEntry::Todo {
                    id,
                    text: task_text.to_string(),
                    done: true,
                    done_at,
                });
            }
            let note = line.strip_prefix("> ").unwrap_or(line).trim();
            (!note.is_empty()).then(|| DailyEntry::Note(note.to_string()))
        })
        .collect()
}

pub fn new_task_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let time = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    format!("{time}-{}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed))
}

fn split_task_id(text: &str) -> (&str, String) {
    if let Some((body, id)) = text.rsplit_once("<!-- task:") {
        if let Some(id) = id.strip_suffix(" -->") {
            if !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
                return (body.trim_end(), id.to_string());
            }
        }
    }
    (text, String::new())
}

pub fn daily_dates() -> Vec<String> {
    let Some(dir) = data_dir() else { return Vec::new() };
    let Ok(files) = fs::read_dir(dir.join("daily")) else { return Vec::new() };
    let mut dates: Vec<_> = files.filter_map(Result::ok).filter_map(|file| {
        let name = file.file_name().into_string().ok()?;
        let date = name.strip_suffix(".md")?;
        let bytes = date.as_bytes();
        (bytes.len() == 10 && bytes[4] == b'-' && bytes[7] == b'-'
            && bytes.iter().enumerate().all(|(i, b)| i == 4 || i == 7 || b.is_ascii_digit()))
            .then(|| date.to_string())
    }).collect();
    dates.sort_by(|a, b| b.cmp(a));
    dates
}

fn split_done_timestamp(s: &str) -> (&str, Option<String>) {
    if let Some((left, time)) = s.rsplit_once(" @ ") {
        let time = time.trim();
        let valid_hhmm = time.len() == 5
            && time.as_bytes()[2] == b':'
            && time[..2].chars().all(|c| c.is_ascii_digit())
            && time[3..].chars().all(|c| c.is_ascii_digit());
        if valid_hhmm {
            return (left.trim(), Some(time.to_string()));
        }
    }
    (s, None)
}

fn format_daily(date: &str, items: &[DailyEntry]) -> String {
    let mut out = format!("# {date}\n\n## Todo\n");
    for item in items {
        match item {
            DailyEntry::Todo { id, text, done, done_at } => {
                let text = text.trim();
                if text.is_empty() {
                    continue;
                }
                let mark = if *done { "x" } else { " " };
                out.push_str(&format!("- [{mark}] {text}"));
                if *done {
                    if let Some(time) = done_at { out.push_str(&format!(" @ {time}")); }
                }
                if !id.is_empty() { out.push_str(&format!(" <!-- task:{id} -->")); }
                out.push('\n');
            }
            DailyEntry::Note(text) => out.push_str(&format!("{}\n", text.trim())),
        }
    }
    out
}

pub fn load_settings() -> AppSettings {
    let Some(path) = settings_path() else {
        return AppSettings::default();
    };
    let Ok(text) = fs::read_to_string(path) else {
        return AppSettings::default();
    };
    parse_settings(&text)
}

pub fn save_settings(settings: &AppSettings) {
    let Some(path) = settings_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(path, format_settings(settings));
}

pub fn read_legacy_history() -> std::io::Result<Vec<HistoryEntry>> {
    let Some(path) = history_path() else {
        return Err(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "APPDATA is unavailable",
        ));
    };
    match fs::read_to_string(path) {
        Ok(text) => Ok(parse_history(&text)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
fn summary_for_date(entries: &[HistoryEntry], date: &str) -> (u64, u32) {
    let mut mins = 0u64;
    let mut count = 0u32;
    for entry in entries {
        if entry.date == date && entry.phase == "Work" {
            mins += entry.minutes;
            count += 1;
        }
    }
    (mins, count)
}

/// Format the local finish time (`HH:MM`) `secs_ahead` from now.
pub fn finish_time_hhmm(secs_ahead: u64) -> String {
    let now = local_system_time();
    let total_mins = now.hour as u64 * 60 + now.minute as u64 + secs_ahead.div_ceil(60);
    let hour = (total_mins / 60) % 24;
    let minute = total_mins % 60;
    format!("{hour:02}:{minute:02}")
}

fn local_system_time() -> SystemTime {
    let mut st = SystemTime {
        year: 0,
        month: 0,
        day_of_week: 0,
        day: 0,
        hour: 0,
        minute: 0,
        second: 0,
        milliseconds: 0,
    };
    // SAFETY: `st` is a valid mutable `SYSTEMTIME` struct.
    unsafe {
        GetLocalTime(&mut st);
    }
    st
}

fn local_date_time() -> (String, String) {
    let st = local_system_time();
    (
        format!("{:04}-{:02}-{:02}", st.year, st.month, st.day),
        format!("{:02}:{:02}", st.hour, st.minute),
    )
}

pub fn local_timestamp() -> String {
    let st = local_system_time();
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        st.year, st.month, st.day, st.hour, st.minute, st.second
    )
}

fn parse_settings(text: &str) -> AppSettings {
    let mut out = AppSettings::default();
    for line in text.lines() {
        let line = line.trim();
        let Some((key, val)) = line.split_once(':') else {
            continue;
        };
        let key = key.trim();
        let val = val.trim();
        match key {
            "work_min" => {
                if let Ok(m) = val.parse::<u64>() {
                    out.config.work_secs = m.clamp(1, 180) * 60;
                }
            }
            "short_break_min" => {
                if let Ok(m) = val.parse::<u64>() {
                    out.config.short_break_secs = m.clamp(1, 60) * 60;
                }
            }
            "long_break_min" => {
                if let Ok(m) = val.parse::<u64>() {
                    out.config.long_break_secs = m.clamp(1, 90) * 60;
                }
            }
            "long_break_after" => {
                if let Ok(n) = val.parse::<u32>() {
                    out.config.long_break_after = n.clamp(1, 12);
                }
            }
            "auto_start" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.config.auto_start = b;
                }
            }
            "background" => {
                if let Some(background) = Background::from_str(val) {
                    out.background = background;
                }
            }
            "on_top" => {
                if let Some(mode) = OnTopMode::from_str(val) {
                    out.on_top = mode;
                }
            }
            // Old settings file used a true/false switch.
            "always_on_top" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.on_top = if b {
                        OnTopMode::All
                    } else {
                        OnTopMode::CompactOnly
                    };
                }
            }
            "sound_enabled" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.sound_enabled = b;
                }
            }
            "sound_kind" => {
                if let Some(kind) = SoundKind::from_str(val) {
                    out.sound_kind = kind;
                }
            }
            "custom_sound_path" => {
                out.custom_sound_path = val.to_string();
            }
            "global_hotkey" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.global_hotkey = b;
                }
            }
            "theme" => match val.to_ascii_lowercase().as_str() {
                "light" => out.theme = ThemeMode::Light,
                "dark" => out.theme = ThemeMode::Dark,
                "frost" => out.theme = ThemeMode::Frost,
                "frost-light" | "frost_light" => out.theme = ThemeMode::FrostLight,
                "slate" => out.theme = ThemeMode::Slate,
                _ => {}
            },
            "show_presets" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.show_presets = b;
                }
            }
            "show_nudges" => {
                if let Ok(b) = val.parse::<bool>() {
                    out.show_nudges = b;
                }
            }
            _ => {}
        }
    }
    // Keep defaults if file was empty.
    if out.config.work_secs == 0 {
        out.config.work_secs = DEFAULT_WORK_SECS;
    }
    if out.config.short_break_secs == 0 {
        out.config.short_break_secs = DEFAULT_SHORT_BREAK_SECS;
    }
    if out.config.long_break_secs == 0 {
        out.config.long_break_secs = DEFAULT_LONG_BREAK_SECS;
    }
    if out.config.long_break_after == 0 {
        out.config.long_break_after = DEFAULT_LONG_BREAK_AFTER;
    }
    out
}

fn format_settings(s: &AppSettings) -> String {
    let theme = match s.theme {
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
        ThemeMode::Frost => "frost",
        ThemeMode::FrostLight => "frost-light",
        ThemeMode::Slate => "slate",
    };
    format!(
        "# Pomotrax settings\n\n\
         work_min: {}\n\
         short_break_min: {}\n\
         long_break_min: {}\n\
         long_break_after: {}\n\
         auto_start: {}\n\
         on_top: {}\n\
         background: {}\n\
         sound_enabled: {}\n\
         sound_kind: {}\n\
         custom_sound_path: {}\n\
         global_hotkey: {}\n\
         show_presets: {}\n\
         show_nudges: {}\n\
         theme: {theme}\n",
        s.config.work_secs / 60,
        s.config.short_break_secs / 60,
        s.config.long_break_secs / 60,
        s.config.long_break_after,
        s.config.auto_start,
        s.on_top.as_str(),
        s.background.as_str(),
        s.sound_enabled,
        s.sound_kind.as_str(),
        s.custom_sound_path,
        s.global_hotkey,
        s.show_presets,
        s.show_nudges,
    )
}

fn parse_history(text: &str) -> Vec<HistoryEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("- ") else {
            continue;
        };
        let (main_part, label) = match rest.split_once(" — ") {
            Some((left, right)) => {
                let t = right.trim();
                (left, (!t.is_empty()).then(|| t.to_string()))
            }
            None => (rest, None),
        };
        let mut parts = main_part.split_whitespace();
        let Some(date) = parts.next() else { continue };
        let Some(time) = parts.next() else { continue };
        let remaining: Vec<&str> = parts.collect();
        if remaining.len() < 3 || *remaining.last().unwrap_or(&"") != "min" {
            continue;
        }
        let Ok(minutes) = remaining[remaining.len() - 2].parse::<u64>() else {
            continue;
        };
        let phase = remaining[..remaining.len() - 2].join(" ");
        entries.push(HistoryEntry {
            date: date.to_string(),
            time: time.to_string(),
            phase,
            minutes,
            label,
        });
    }
    entries.reverse();
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_settings_markdown() {
        let settings = AppSettings {
            config: TimerConfig {
                work_secs: 50 * 60,
                short_break_secs: 10 * 60,
                long_break_secs: 20 * 60,
                long_break_after: 3,
                auto_start: false,
            },
            on_top: OnTopMode::CompactOnly,
            background: Background::Aurora,
            sound_enabled: false,
            sound_kind: SoundKind::Bell,
            custom_sound_path: r"C:\Sounds\bell.wav".into(),
            global_hotkey: true,
            theme: ThemeMode::Light,
            show_presets: true,
            show_nudges: true,
        };
        let md = format_settings(&settings);
        assert_eq!(parse_settings(&md), settings);
    }

    #[test]
    fn round_trips_frost_theme() {
        let mut settings = AppSettings::default();
        settings.theme = ThemeMode::Frost;
        assert_eq!(parse_settings(&format_settings(&settings)), settings);
    }

    #[test]
    fn round_trips_new_themes() {
        for theme in [ThemeMode::FrostLight, ThemeMode::Slate] {
            let mut settings = AppSettings::default();
            settings.theme = theme;
            assert_eq!(parse_settings(&format_settings(&settings)), settings);
        }
    }

    #[test]
    fn summarizes_work_for_a_given_date() {
        let entries = vec![
            HistoryEntry {
                date: "2026-12-27".into(),
                time: "10:00".into(),
                phase: "Work".into(),
                minutes: 30,
                label: None,
            },
            HistoryEntry {
                date: "2026-12-27".into(),
                time: "10:31".into(),
                phase: "Short break".into(),
                minutes: 1,
                label: None,
            },
            HistoryEntry {
                date: "2026-12-27".into(),
                time: "11:00".into(),
                phase: "Work".into(),
                minutes: 25,
                label: Some("Docs".into()),
            },
            HistoryEntry {
                date: "2026-12-26".into(),
                time: "15:00".into(),
                phase: "Work".into(),
                minutes: 50,
                label: None,
            },
        ];
        assert_eq!(summary_for_date(&entries, "2026-12-27"), (55, 2));
    }

    #[test]
    fn invalid_settings_fall_back_to_defaults() {
        let parsed = parse_settings("work_min: banana\ntheme: neon\nunknown: 123\n");
        assert_eq!(parsed, AppSettings::default());
    }

    #[test]
    fn parses_history_newest_first() {
        let md = "# Pomotrax history\n\n\
                  - 2026-12-27 14:05 Work 30 min\n\
                  - 2026-12-27 14:35 Short break 1 min — Stretch\n";
        let list = parse_history(md);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].phase, "Short break");
        assert_eq!(list[0].minutes, 1);
        assert_eq!(list[0].label.as_deref(), Some("Stretch"));
        assert_eq!(list[1].phase, "Work");
        assert_eq!(list[1].minutes, 30);
        assert_eq!(list[1].label, None);
    }

    #[test]
    fn todos_roundtrip() {
        let items = vec![
            TodoItem {
                text: "Write docs".into(),
                done: false,
            },
            TodoItem {
                text: "Fix drag".into(),
                done: true,
            },
        ];
        let md = format_todos(&items);
        assert_eq!(parse_todos(&md), items);
    }

    #[test]
    fn daily_roundtrip_todos_timestamps_and_notes() {
        let items = vec![
            DailyEntry::Todo {
                id: "test-1".into(),
                text: "Ship Todo card".into(),
                done: true,
                done_at: Some("21:48".into()),
            },
            DailyEntry::Todo {
                id: "test-2".into(),
                text: "Test @ mention in task".into(),
                done: false,
                done_at: None,
            },
            DailyEntry::Note("Focus on RAM usage".into()),
        ];
        let md = format_daily("2026-12-29", &items);
        assert_eq!(parse_daily(&md), items);
    }

    #[test]
    fn shifts_dates_across_month_and_leap_boundaries() {
        assert_eq!(shift_date("2027-01-02", 1), "2027-01-03");
        assert_eq!(shift_date("2027-01-31", 1), "2027-02-01");
        assert_eq!(shift_date("2027-01-01", -1), "2026-12-31");
        assert_eq!(shift_date("2024-02-28", 1), "2024-02-29");
        assert_eq!(shift_date("2024-02-29", 1), "2024-03-01");
        assert_eq!(shift_date("2025-02-28", 1), "2025-03-01");
    }

    #[test]
    fn ignores_empty_todo_comment_and_skips_saving_empty_todos() {
        let md = "# 2027-01-03\n\n## Todo\n- [ ] <!-- task:1798895796704343500-15532-0 -->\n";
        assert!(parse_daily(md).is_empty());

        let formatted = format_daily(
            "2027-01-03",
            &[DailyEntry::Todo {
                id: "empty-1".into(),
                text: "   ".into(),
                done: false,
                done_at: None,
            }],
        );
        assert!(!formatted.contains("<!-- task:"));
    }
}
