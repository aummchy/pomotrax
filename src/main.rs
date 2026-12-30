mod alert;
mod dialog;
mod storage;
mod theme;
mod timer;
mod topmost;
mod tray;
mod ui;

use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use gpui::{
    App, AppContext, Bounds, Context, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, MouseButton, ParentElement, QuitMode, Render, Styled, TaskExt, Window,
    WindowBounds, WindowOptions, div, px, size,
};
use gpui_platform::application;
use storage::{AppSettings, DailyEntry, HistoryEntry, SoundKind, TodoItem};
use theme::{Palette, ThemeMode};
use timer::{Phase, Timer, TimerConfig};
use tray::TrayEvent;

const FULL_WIDTH: f32 = 560.0;
const FULL_HEIGHT: f32 = 700.0;
const COMPACT_WIDTH: f32 = 286.0;
const COMPACT_HEIGHT: f32 = 76.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Timer,
    Todo,
    Config,
    Settings,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditTarget {
    Clock,
    FocusLabel,
    DailyLine(usize),
    NewTodo,
    Field(Field),
}

/// A number field on the config screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Work,
    ShortBreak,
    LongBreak,
    LongBreakAfter,
}

impl Field {
    /// Min/max for each config slider (minutes, or cycles for LongBreakAfter).
    fn slider_range(self) -> (u64, u64) {
        match self {
            Field::Work => (1, 180),
            Field::ShortBreak => (1, 60),
            Field::LongBreak => (1, 90),
            Field::LongBreakAfter => (1, 12),
        }
    }

    fn set_value(self, config: &mut TimerConfig, val: u64) {
        match self {
            Field::Work => config.work_secs = val.clamp(1, 180) * 60,
            Field::ShortBreak => config.short_break_secs = val.clamp(1, 60) * 60,
            Field::LongBreak => config.long_break_secs = val.clamp(1, 90) * 60,
            Field::LongBreakAfter => config.long_break_after = (val as u32).clamp(1, 12),
        }
    }
}

fn push_capped(buf: &mut String, text: &str, max_chars: usize) {
    let mut count = buf.chars().count();
    for ch in text.chars() {
        if count >= max_chars {
            break;
        }
        if !ch.is_control() {
            buf.push(ch);
            count += 1;
        }
    }
}

fn pop_word(buf: &mut String) {
    while buf.chars().last().is_some_and(|c| c.is_whitespace()) {
        buf.pop();
    }
    while buf.chars().last().is_some_and(|c| !c.is_whitespace()) {
        buf.pop();
    }
}

struct Pomotrax {
    timer: Timer,
    screen: Screen,
    compact: bool,
    always_on_top: bool,
    sound_enabled: bool,
    sound_kind: SoundKind,
    custom_sound_path: String,
    global_hotkey: bool,
    theme_mode: ThemeMode,
    show_presets: bool,
    show_nudges: bool,
    history: Vec<HistoryEntry>,
    todos: Vec<TodoItem>,
    daily_date: String,
    daily_entries: Vec<DailyEntry>,
    focus_label: String,
    editing: Option<EditTarget>,
    edit_buffer: String,
    dragging_slider: Option<Field>,
    export_note: Option<String>,
    focus_handle: FocusHandle,
    tray: Receiver<TrayEvent>,
    quitting: bool,
}

impl Focusable for Pomotrax {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Pomotrax {
    fn new(
        cx: &mut Context<Self>,
        window: &Window,
        tray: Receiver<TrayEvent>,
        settings: AppSettings,
    ) -> Self {
        // One 100 ms loop handles tray events promptly and ticks the timer via Instant.
        cx.spawn_in(window, async move |this, cx| {
            let mut date_checks = 0u32;
            let mut last_tick: Option<Instant> = None;
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let updated = this.update_in(cx, |view, window, cx| {
                    let mut dirty = false;
                    while let Ok(event) = view.tray.try_recv() {
                        match event {
                            TrayEvent::ToggleWindow => {
                                if topmost::is_visible(window) {
                                    topmost::hide(window);
                                } else {
                                    topmost::show(window);
                                }
                            }
                            TrayEvent::StartPause => {
                                view.timer.toggle();
                                dirty = true;
                            }
                            TrayEvent::Skip => {
                                view.timer.skip();
                                dirty = true;
                            }
                            TrayEvent::Exit => {
                                view.quitting = true;
                            }
                        }
                    }
                    if view.quitting {
                        tray::stop();
                        cx.quit();
                        return false;
                    }
                    date_checks += 1;
                    if date_checks >= 10 {
                        date_checks = 0;
                        let today = storage::today_date();
                        if today != view.daily_date {
                            view.daily_date = today;
                            view.daily_entries = storage::load_daily(&view.daily_date);
                            dirty = true;
                        }
                    }
                    if view.timer.is_running() {
                        let now = Instant::now();
                        let prev = *last_tick.get_or_insert(now);
                        let elapsed_secs = now.duration_since(prev).as_secs();
                        if elapsed_secs > 0 {
                            last_tick = Some(prev + Duration::from_secs(elapsed_secs));
                            let finished_secs = view.timer.total_secs();
                            if let Some(finished) = view.timer.tick(elapsed_secs) {
                                storage::append_history(finished, finished_secs, &view.focus_label);
                                view.history = storage::load_history();
                                view.alert(finished);
                            }
                            dirty = true;
                        }
                    } else {
                        last_tick = None;
                    }
                    tray::set_running(view.timer.is_running());
                    tray::set_tooltip(&format!(
                        "Pomotrax — {} · {}",
                        view.timer.phase().label(),
                        view.timer.formatted_remaining()
                    ));
                    if dirty {
                        topmost::set_taskbar_progress(
                            window,
                            view.timer.progress(),
                            view.timer.is_running(),
                        );
                        cx.notify();
                    }
                    true
                });
                if !matches!(updated, Ok(true)) {
                    return;
                }
            }
        })
        .detach();

        topmost::set_taskbar_progress(window, 0.0, false);
        tray::set_global_hotkey(settings.global_hotkey);

        let daily_date = storage::today_date();
        let daily_entries = storage::load_daily(&daily_date);

        Self {
            timer: Timer::new(settings.config),
            screen: Screen::Timer,
            compact: false,
            always_on_top: settings.always_on_top,
            sound_enabled: settings.sound_enabled,
            sound_kind: settings.sound_kind,
            custom_sound_path: settings.custom_sound_path,
            global_hotkey: settings.global_hotkey,
            theme_mode: settings.theme,
            history: storage::load_history(),
            todos: storage::load_todos(),
            daily_date,
            daily_entries,
            focus_label: String::new(),
            editing: None,
            edit_buffer: String::new(),
            dragging_slider: None,
            show_presets: settings.show_presets,
            show_nudges: settings.show_nudges,
            export_note: None,
            focus_handle: cx.focus_handle(),
            tray,
            quitting: false,
        }
    }

    fn save_settings(&self) {
        storage::save_settings(&AppSettings {
            config: self.timer.config(),
            always_on_top: self.always_on_top,
            sound_enabled: self.sound_enabled,
            sound_kind: self.sound_kind,
            custom_sound_path: self.custom_sound_path.clone(),
            global_hotkey: self.global_hotkey,
            theme: self.theme_mode,
            show_presets: self.show_presets,
            show_nudges: self.show_nudges,
        });
    }

    fn set_field_minutes(&mut self, field: Field, val: u64) {
        let mut config = self.timer.config();
        field.set_value(&mut config, val);
        self.timer.set_config(config);
    }

    fn finish_slider_drag(&mut self) {
        if self.dragging_slider.take().is_some() {
            self.save_settings();
        }
    }

    fn toggle_show_presets(&mut self) {
        self.show_presets = !self.show_presets;
        self.save_settings();
    }

    fn toggle_show_nudges(&mut self) {
        self.show_nudges = !self.show_nudges;
        self.save_settings();
    }

    fn apply_preset(&mut self, work_min: u64, short_min: u64) {
        let mut config = self.timer.config();
        config.work_secs = work_min * 60;
        config.short_break_secs = short_min * 60;
        self.timer.set_config(config);
        self.editing = None;
        self.save_settings();
    }

    fn toggle_auto_start(&mut self) {
        let mut config = self.timer.config();
        config.auto_start = !config.auto_start;
        self.timer.set_config(config);
        self.save_settings();
    }

    fn toggle_always_on_top(&mut self, window: &mut Window) {
        self.always_on_top = !self.always_on_top;
        topmost::set_always_on_top(window, self.always_on_top);
        self.save_settings();
    }

    fn toggle_sound(&mut self) {
        self.sound_enabled = !self.sound_enabled;
        self.save_settings();
    }

    fn toggle_global_hotkey(&mut self) {
        self.global_hotkey = !self.global_hotkey;
        tray::set_global_hotkey(self.global_hotkey);
        self.save_settings();
    }

    fn set_sound_kind(&mut self, kind: SoundKind) {
        self.sound_kind = kind;
        self.save_settings();
    }

    fn toggle_theme(&mut self) {
        self.theme_mode = match self.theme_mode {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        self.save_settings();
    }

    fn toggle_compact(&mut self, window: &mut Window) {
        self.compact = !self.compact;
        self.editing = None;
        if self.compact {
            self.screen = Screen::Timer;
            window.resize(size(px(COMPACT_WIDTH), px(COMPACT_HEIGHT)));
        } else {
            window.resize(size(px(FULL_WIDTH), px(FULL_HEIGHT)));
        }
    }

    fn reset_defaults(&mut self, window: &mut Window) {
        let defaults = AppSettings::default();
        self.timer.set_config(defaults.config);
        self.always_on_top = defaults.always_on_top;
        self.sound_enabled = defaults.sound_enabled;
        self.sound_kind = defaults.sound_kind;
        self.custom_sound_path = defaults.custom_sound_path;
        self.global_hotkey = defaults.global_hotkey;
        self.theme_mode = defaults.theme;
        self.show_presets = defaults.show_presets;
        self.show_nudges = defaults.show_nudges;
        topmost::set_always_on_top(window, self.always_on_top);
        tray::set_global_hotkey(self.global_hotkey);
        self.editing = None;
        self.save_settings();
    }

    fn start_edit(&mut self, target: EditTarget, initial: u64) {
        self.editing = Some(target);
        self.edit_buffer = initial.to_string();
    }

    fn commit_edit(&mut self) {
        let Some(target) = self.editing.take() else {
            return;
        };
        if target == EditTarget::FocusLabel {
            self.focus_label = self.edit_buffer.trim().to_string();
            self.edit_buffer.clear();
            return;
        }
        if target == EditTarget::NewTodo {
            let text = self.edit_buffer.trim().to_string();
            if !text.is_empty() {
                self.todos.push(TodoItem { text, done: false });
                storage::save_todos(&self.todos);
            }
            self.edit_buffer.clear();
            return;
        }
        if let EditTarget::DailyLine(idx) = target {
            let text = self.edit_buffer.clone();
            self.set_daily_line_text(idx, &text);
            storage::save_daily(&self.daily_date, &self.daily_entries);
            self.edit_buffer.clear();
            return;
        }
        if let Ok(val) = self.edit_buffer.parse::<u64>() {
            match target {
                EditTarget::Clock => {
                    self.timer.set_current_minutes(val);
                    self.save_settings();
                }
                EditTarget::Field(field) => {
                    let mut config = self.timer.config();
                    field.set_value(&mut config, val);
                    self.timer.set_config(config);
                    self.save_settings();
                }
                EditTarget::FocusLabel | EditTarget::DailyLine(_) | EditTarget::NewTodo => {}
            }
        }
        self.edit_buffer.clear();
    }

    fn set_daily_line_text(&mut self, index: usize, text: &str) {
        if let Some(entry) = self.daily_entries.get_mut(index) {
            match entry {
                DailyEntry::Todo { text: t, .. } | DailyEntry::Note(t) => {
                    *t = text.to_string();
                }
            }
        }
    }

    fn sync_active_daily_line(&mut self) {
        if let Some(EditTarget::DailyLine(idx)) = self.editing {
            let text = self.edit_buffer.clone();
            self.set_daily_line_text(idx, &text);
            storage::save_daily(&self.daily_date, &self.daily_entries);
        }
    }

    fn focus_daily_line(&mut self, index: usize) {
        if let Some(EditTarget::DailyLine(prev)) = self.editing {
            if prev != index {
                let text = self.edit_buffer.clone();
                self.set_daily_line_text(prev, &text);
                storage::save_daily(&self.daily_date, &self.daily_entries);
            }
        }
        if let Some(entry) = self.daily_entries.get(index) {
            self.edit_buffer = entry.text().to_string();
            self.editing = Some(EditTarget::DailyLine(index));
        }
    }

    fn open_todo_screen(&mut self) {
        if self.daily_entries.is_empty() {
            self.daily_entries.push(DailyEntry::Todo {
                text: String::new(),
                done: false,
                done_at: None,
            });
            storage::save_daily(&self.daily_date, &self.daily_entries);
        }
        let target_idx = self.daily_entries.len().saturating_sub(1);
        self.screen = Screen::Todo;
        self.focus_daily_line(target_idx);
    }

    fn insert_daily_todo(&mut self) {
        self.sync_active_daily_line();
        let insert_at = match self.editing {
            Some(EditTarget::DailyLine(idx)) => (idx + 1).min(self.daily_entries.len()),
            _ => self.daily_entries.len(),
        };
        self.daily_entries.insert(
            insert_at,
            DailyEntry::Todo {
                text: String::new(),
                done: false,
                done_at: None,
            },
        );
        storage::save_daily(&self.daily_date, &self.daily_entries);
        self.edit_buffer.clear();
        self.editing = Some(EditTarget::DailyLine(insert_at));
    }

    fn toggle_active_daily_kind(&mut self) {
        self.sync_active_daily_line();
        let Some(EditTarget::DailyLine(idx)) = self.editing else {
            return;
        };
        if let Some(entry) = self.daily_entries.get_mut(idx) {
            let text = entry.text().to_string();
            *entry = match entry {
                DailyEntry::Todo { .. } => DailyEntry::Note(text),
                DailyEntry::Note(_) => DailyEntry::Todo {
                    text,
                    done: false,
                    done_at: None,
                },
            };
            storage::save_daily(&self.daily_date, &self.daily_entries);
        }
    }

    fn toggle_daily_todo(&mut self, index: usize) {
        self.sync_active_daily_line();
        if let Some(DailyEntry::Todo { done, done_at, .. }) = self.daily_entries.get_mut(index) {
            *done = !*done;
            *done_at = if *done {
                Some(storage::current_hhmm())
            } else {
                None
            };
            storage::save_daily(&self.daily_date, &self.daily_entries);
        }
    }

    fn remove_daily_entry(&mut self, index: usize) {
        if index >= self.daily_entries.len() {
            return;
        }
        self.sync_active_daily_line();
        self.daily_entries.remove(index);
        if self.daily_entries.is_empty() {
            self.daily_entries.push(DailyEntry::Todo {
                text: String::new(),
                done: false,
                done_at: None,
            });
        }
        storage::save_daily(&self.daily_date, &self.daily_entries);
        let next_idx = index.min(self.daily_entries.len().saturating_sub(1));
        self.edit_buffer = self.daily_entries[next_idx].text().to_string();
        self.editing = Some(EditTarget::DailyLine(next_idx));
    }

    fn toggle_todo(&mut self, index: usize) {
        if let Some(item) = self.todos.get_mut(index) {
            item.done = !item.done;
            storage::save_todos(&self.todos);
        }
    }

    fn remove_todo(&mut self, index: usize) {
        if index < self.todos.len() {
            self.todos.remove(index);
            storage::save_todos(&self.todos);
        }
    }

    fn select_todo_as_focus(&mut self, index: usize) {
        if let Some(item) = self.todos.get(index) {
            self.focus_label = item.text.clone();
        }
    }

    fn cancel_edit(&mut self) {
        self.editing = None;
        self.edit_buffer.clear();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        let ctrl = event.keystroke.modifiers.control;

        if let Some(target) = self.editing {
            if let EditTarget::DailyLine(idx) = target {
                match key {
                    "enter" => {
                        self.sync_active_daily_line();
                        let next_is_todo = matches!(
                            self.daily_entries.get(idx),
                            Some(DailyEntry::Todo { .. })
                        );
                        let new_entry = if next_is_todo {
                            DailyEntry::Todo {
                                text: String::new(),
                                done: false,
                                done_at: None,
                            }
                        } else {
                            DailyEntry::Note(String::new())
                        };
                        let insert_at = (idx + 1).min(self.daily_entries.len());
                        self.daily_entries.insert(insert_at, new_entry);
                        storage::save_daily(&self.daily_date, &self.daily_entries);
                        self.edit_buffer.clear();
                        self.editing = Some(EditTarget::DailyLine(insert_at));
                    }
                    "escape" => {
                        self.sync_active_daily_line();
                        self.cancel_edit();
                    }
                    "up" => {
                        if idx > 0 {
                            self.focus_daily_line(idx - 1);
                        }
                    }
                    "down" => {
                        if idx + 1 < self.daily_entries.len() {
                            self.focus_daily_line(idx + 1);
                        }
                    }
                    "backspace" => {
                        if self.edit_buffer.is_empty() {
                            if matches!(self.daily_entries.get(idx), Some(DailyEntry::Todo { .. })) {
                                self.daily_entries[idx] = DailyEntry::Note(String::new());
                                storage::save_daily(&self.daily_date, &self.daily_entries);
                            } else if self.daily_entries.len() > 1 {
                                self.daily_entries.remove(idx);
                                storage::save_daily(&self.daily_date, &self.daily_entries);
                                let prev = idx.saturating_sub(1);
                                self.edit_buffer = self.daily_entries[prev].text().to_string();
                                self.editing = Some(EditTarget::DailyLine(prev));
                            }
                        } else {
                            if ctrl {
                                pop_word(&mut self.edit_buffer);
                            } else {
                                self.edit_buffer.pop();
                            }
                            let text = self.edit_buffer.clone();
                            self.set_daily_line_text(idx, &text);
                        }
                    }
                    _ => {
                        if ctrl && key == "v" {
                            if let Some(text) =
                                cx.read_from_clipboard().and_then(|item| item.text())
                            {
                                push_capped(&mut self.edit_buffer, &text, 120);
                            }
                        } else if !ctrl {
                            if let Some(ch) = event.keystroke.key_char.as_deref() {
                                push_capped(&mut self.edit_buffer, ch, 120);
                            } else if key == "space" {
                                push_capped(&mut self.edit_buffer, " ", 120);
                            }
                        }
                        if matches!(self.daily_entries.get(idx), Some(DailyEntry::Note(_))) {
                            if let Some(rest) = self.edit_buffer.strip_prefix("- [ ] ") {
                                let rest = rest.to_string();
                                self.daily_entries[idx] = DailyEntry::Todo {
                                    text: rest.clone(),
                                    done: false,
                                    done_at: None,
                                };
                                self.edit_buffer = rest;
                            } else if self.edit_buffer == "- " {
                                self.daily_entries[idx] = DailyEntry::Todo {
                                    text: String::new(),
                                    done: false,
                                    done_at: None,
                                };
                                self.edit_buffer.clear();
                            }
                        }
                        let text = self.edit_buffer.clone();
                        self.set_daily_line_text(idx, &text);
                    }
                }
                cx.notify();
                return;
            }
            match key {
                "enter" => self.commit_edit(),
                "escape" => self.cancel_edit(),
                "backspace" => {
                    if ctrl {
                        pop_word(&mut self.edit_buffer);
                    } else {
                        self.edit_buffer.pop();
                    }
                }
                _ if matches!(target, EditTarget::FocusLabel | EditTarget::NewTodo) => {
                    let limit = if target == EditTarget::FocusLabel {
                        40
                    } else {
                        60
                    };
                    if ctrl && key == "v" {
                        if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            push_capped(&mut self.edit_buffer, &text, limit);
                        }
                    } else if !ctrl {
                        if let Some(ch) = event.keystroke.key_char.as_deref() {
                            push_capped(&mut self.edit_buffer, ch, limit);
                        } else if key == "space" {
                            push_capped(&mut self.edit_buffer, " ", limit);
                        }
                    }
                }
                k if k.len() == 1 && k.chars().all(|c| c.is_ascii_digit()) => {
                    if self.edit_buffer.len() < 3 {
                        self.edit_buffer.push_str(k);
                    }
                }
                _ => {}
            }
            cx.notify();
            return;
        }

        if ctrl && key == "m" {
            self.toggle_compact(window);
            cx.notify();
            return;
        }
        if ctrl && key == "t" {
            self.toggle_theme();
            cx.notify();
            return;
        }

        match key {
            "space" if self.screen == Screen::Timer => {
                self.timer.toggle();
                cx.notify();
            }
            "s" if self.screen == Screen::Timer => {
                self.timer.skip();
                cx.notify();
            }
            "r" if self.screen == Screen::Timer => {
                self.timer.reset();
                cx.notify();
            }
            "escape" => {
                if self.compact {
                    self.toggle_compact(window);
                } else if self.screen != Screen::Timer {
                    self.screen = Screen::Timer;
                }
                cx.notify();
            }
            _ => {}
        }
    }

    fn alert(&self, finished: Phase) {
        let (title, text) =
            ui::alert_text(finished, self.timer.phase(), self.timer.is_running());
        if self.sound_enabled {
            alert::play_sound(self.sound_kind, &self.custom_sound_path);
        }
        let _ = alert::notify(title, text);
    }
}

impl Render for Pomotrax {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.focus_handle.is_focused(window) {
            window.focus(&self.focus_handle, cx);
        }
        let theme = Palette::for_mode(self.theme_mode);
        let content = if self.compact {
            self.compact_view(cx, theme).into_any_element()
        } else {
            match self.screen {
                Screen::Timer => self.timer_view(cx, theme).into_any_element(),
                Screen::Todo => self.todo_view(cx, theme).into_any_element(),
                Screen::Config => self.config_view(cx, theme).into_any_element(),
                Screen::Settings => self.settings_view(cx, theme).into_any_element(),
                Screen::History => self.history_view(cx, theme).into_any_element(),
            }
        };
        div()
            .size_full()
            .bg(theme.background)
            .on_mouse_up(MouseButton::Left, cx.listener(|view, _, _, _| {
                view.finish_slider_drag();
            }))
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .child(content)
    }
}

fn main() {
    let settings = storage::load_settings();
    let (tray_sender, tray_receiver) = mpsc::channel();
    tray::start(tray_sender);

    application()
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            let bounds = Bounds::centered(None, size(px(FULL_WIDTH), px(FULL_HEIGHT)), cx);
            let initial_settings = settings.clone();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    ..Default::default()
                },
                move |window, cx| {
                    topmost::disable_snap_and_resize(window);
                    topmost::set_always_on_top(window, initial_settings.always_on_top);
                    window.on_window_should_close(cx, |window, _cx| {
                        topmost::hide(window);
                        false
                    });
                    cx.new(|cx| Pomotrax::new(cx, window, tray_receiver, initial_settings))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
