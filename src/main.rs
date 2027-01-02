mod alert;
mod dialog;
mod sessions;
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
    KeyDownEvent, MouseButton, ParentElement, QuitMode, Render, Styled, StyledImage, TaskExt,
    Window, WindowBounds, WindowOptions, div, px, size,
};
use gpui_platform::application;
use sessions::{Session, Sessions};
use storage::{AppSettings, DailyEntry, OnTopMode, SoundKind};
use theme::{Background, Palette, ThemeMode};
use timer::{Phase, Timer, TimerConfig};
use tray::TrayEvent;

const FULL_WIDTH: f32 = 420.0;
const FULL_HEIGHT: f32 = 580.0;
const SMALL_WIDTH: f32 = 300.0;
const SMALL_HEIGHT: f32 = 60.0;
const TINY_WIDTH: f32 = 150.0;
const TINY_HEIGHT: f32 = 40.0;

#[derive(Clone, Copy, PartialEq, Eq)]
enum WindowMode {
    Full,
    Small,
    Tiny,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Timer,
    Todo,
    Config,
    Settings,
    History,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum HistoryTab {
    Tasks,
    Sessions,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EditTarget {
    FocusLabel,
    HistoryNote(i64),
    DailyLine(usize),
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
    window_mode: WindowMode,
    on_top: OnTopMode,
    sound_enabled: bool,
    sound_kind: SoundKind,
    custom_sound_path: String,
    global_hotkey: bool,
    theme_mode: ThemeMode,
    background: Background,
    show_presets: bool,
    show_nudges: bool,
    history: Vec<Session>,
    history_tab: HistoryTab,
    history_date: Option<String>,
    sessions: Option<Sessions>,
    active_session: Option<i64>,
    previous_note: String,
    expanded_session: Option<i64>,
    session_error: Option<String>,
    last_checkpoint: Instant,
    pending_finishes: Vec<(i64, u64, String, String)>,
    daily_date: String,
    daily_entries: Vec<DailyEntry>,
    todo_date: String,
    todo_entries: Vec<DailyEntry>,
    selected_task: Option<(String, String)>,
    task_selector_open: bool,
    history_days: Vec<(String, Vec<DailyEntry>)>,
    expanded_task: Option<String>,
    focus_label: String,
    editing: Option<EditTarget>,
    edit_buffer: String,
    dragging_slider: Option<Field>,
    export_note: Option<String>,
    focus_handle: FocusHandle,
    window_handle: Option<usize>,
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
        let taskbar_handle = topmost::hwnd(window).map(|handle| handle as usize);
        cx.spawn_in(window, async move |this, cx| {
            let mut date_checks = 0u32;
            let mut last_update_warning: Option<Instant> = None;
            let mut last_unexpected_warning: Option<Instant> = None;
            let mut update_failure_since: Option<Instant> = None;
            let mut tick_delay = Duration::from_millis(100);
            loop {
                cx.background_executor()
                    .timer(tick_delay)
                    .await;
                let updated = cx.update(|_, app| {
                    this.update(app, |view, cx| {
                        let mut dirty = view.advance_timer();
                        let mut toggle_window = false;
                        while let Ok(event) = view.tray.try_recv() {
                            match event {
                                TrayEvent::ToggleWindow => {
                                    toggle_window = !toggle_window;
                                }
                                TrayEvent::StartPause => {
                                    view.toggle_timer();
                                    dirty = true;
                                }
                                TrayEvent::Skip => {
                                    view.skip_timer();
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
                            return (false, None, false);
                        }
                        date_checks += 1;
                        if date_checks >= 10 {
                            date_checks = 0;
                            let today = storage::today_date();
                            if today != view.daily_date {
                                let was_viewing_today = view.todo_date == view.daily_date;
                                view.daily_date = today;
                                view.daily_entries = storage::load_daily(&view.daily_date);
                                if was_viewing_today {
                                    view.todo_date = view.daily_date.clone();
                                    view.todo_entries = view.daily_entries.clone();
                                }
                                dirty = true;
                            }
                        }
                        tray::set_running(view.timer.is_running());
                        tray::set_tooltip(&format!(
                            "Pomotrax — {} · {}",
                            view.timer.phase().label(),
                            view.timer.formatted_remaining()
                        ));
                        if dirty {
                            cx.notify();
                        }
                        (
                            true,
                            dirty.then(|| (view.timer.progress(), view.timer.is_running())),
                            toggle_window,
                        )
                    })
                });
                match updated {
                    Ok(Ok((true, progress, toggle_window))) => {
                        update_failure_since = None;
                        last_update_warning = None;
                        last_unexpected_warning = None;
                        tick_delay = Duration::from_millis(100);
                        if toggle_window {
                            if let Some(handle) = taskbar_handle {
                                topmost::toggle_visibility_for_handle(handle);
                            }
                        }
                        if let (Some(handle), Some((progress, running))) =
                            (taskbar_handle, progress)
                        {
                            topmost::set_taskbar_progress_for_handle(handle, progress, running);
                        }
                    }
                    Ok(Ok((false, _, _))) => return,
                    Ok(Err(error)) => {
                        eprintln!("Countdown view was released: {error:#}");
                        return;
                    }
                    Err(error) => {
                        if this.upgrade().is_none() {
                            return;
                        }
                        let borrow_conflict = error.is::<std::cell::BorrowMutError>();
                        if !borrow_conflict {
                            update_failure_since = None;
                            tick_delay = Duration::from_millis(100);
                            if last_unexpected_warning
                                .is_none_or(|last| last.elapsed() >= Duration::from_secs(10))
                            {
                                eprintln!("Unexpected countdown update failure: {error:#}");
                                last_unexpected_warning = Some(Instant::now());
                            }
                            continue;
                        }
                        // GPUI can temporarily hold the app while dispatching input.
                        let failure_since = update_failure_since.get_or_insert_with(Instant::now);
                        tick_delay = Duration::from_millis(16);
                        if failure_since.elapsed() >= Duration::from_secs(2)
                            && last_update_warning
                            .is_none_or(|last| last.elapsed() >= Duration::from_secs(10))
                        {
                            eprintln!("Countdown window update failed; retrying: {error:#}");
                            last_update_warning = Some(Instant::now());
                        }
                    }
                }
            }
        })
        .detach();

        topmost::set_taskbar_progress(window, 0.0, false);
        tray::set_global_hotkey(settings.global_hotkey);

        let daily_date = storage::today_date();
        let daily_entries = storage::load_daily(&daily_date);
        let mut timer = Timer::new(settings.config);
        let mut session_error = None;
        let sessions = storage::data_dir()
            .ok_or_else(|| "APPDATA is unavailable".into())
            .and_then(|dir| Sessions::open(&dir.join("pomotrax.db")))
            .map_err(|err| {
                session_error = Some(format!("Session storage unavailable: {err}"));
            })
            .ok();
        let history = sessions
            .as_ref()
            .and_then(|db| db.history().ok())
            .unwrap_or_default();
        let previous_note = history
            .iter()
            .find(|s| s.phase == "Work" && !s.note.is_empty())
            .map(|s| s.note.clone())
            .unwrap_or_default();
        let mut selected_task = None;
        let mut active_session = None;
        let mut focus_label = String::new();
        if let Some(db) = &sessions {
            match db.recover() {
                Ok(Some(draft)) => {
                    if let Some(planned) = draft.planned {
                        timer.restore_work(planned, draft.elapsed);
                        active_session = Some(draft.id);
                        focus_label = draft.note;
                        selected_task = draft.task_id.zip(draft.task_name);
                    }
                }
                Ok(None) => {}
                Err(err) => session_error = Some(format!("Recovery failed: {err}")),
            }
        }

        Self {
            timer,
            screen: Screen::Timer,
            window_mode: WindowMode::Full,
            on_top: settings.on_top,
            sound_enabled: settings.sound_enabled,
            sound_kind: settings.sound_kind,
            custom_sound_path: settings.custom_sound_path,
            global_hotkey: settings.global_hotkey,
            theme_mode: settings.theme,
            background: settings.background,
            history,
            history_tab: HistoryTab::Tasks,
            history_date: None,
            sessions,
            active_session,
            previous_note,
            expanded_session: None,
            session_error,
            last_checkpoint: Instant::now(),
            pending_finishes: Vec::new(),
            daily_date: daily_date.clone(),
            daily_entries: daily_entries.clone(),
            todo_date: daily_date,
            todo_entries: daily_entries,
            selected_task,
            task_selector_open: false,
            history_days: Vec::new(),
            expanded_task: None,
            focus_label,
            editing: None,
            edit_buffer: String::new(),
            dragging_slider: None,
            show_presets: settings.show_presets,
            show_nudges: settings.show_nudges,
            export_note: None,
            focus_handle: cx.focus_handle(),
            window_handle: taskbar_handle,
            tray,
            quitting: false,
        }
    }

    fn advance_timer(&mut self) -> bool {
        let previous_remaining = self.timer.remaining_secs();
        let previous_phase = self.timer.phase();
        let previous_elapsed = self.timer.elapsed_secs();
        let previous_running = self.timer.is_running();
        let finished = self.timer.poll_at(Instant::now());
        let completed = !finished.is_empty();
        let changed = previous_remaining != self.timer.remaining_secs()
            || previous_phase != self.timer.phase()
            || previous_running != self.timer.is_running()
            || !finished.is_empty();
        for (index, (phase, seconds)) in finished.into_iter().enumerate() {
            if phase == Phase::Work {
                self.sync_focus_note();
                let elapsed = if index == 0 && previous_phase == Phase::Work {
                    previous_elapsed.saturating_add(previous_remaining)
                } else {
                    seconds
                };
                if self.active_session.is_none() {
                    if let Some(db) = &self.sessions {
                        if let Err(err) = db.record_completed_work(elapsed, &self.focus_label, self.selected_task.as_ref().map(|(id, name)| (id.as_str(), name.as_str()))) {
                            self.session_error = Some(format!("Could not save session: {err}"));
                        }
                    }
                }
                self.finish_session(elapsed, "Completed");
            } else if let Some(db) = &self.sessions {
                if let Err(err) = db.record_break(phase.label(), seconds) {
                    self.session_error = Some(format!("Could not save break: {err}"));
                }
            }
            self.alert(phase);
        }
        if completed {
            self.refresh_history();
            self.ensure_session();
        }
        if self.last_checkpoint.elapsed() >= Duration::from_secs(15) {
            self.checkpoint_session();
            self.retry_finishes();
        }
        changed
    }

    fn sync_focus_note(&mut self) {
        if self.editing == Some(EditTarget::FocusLabel) {
            self.focus_label = self.edit_buffer.trim().to_string();
            self.editing = None;
            self.edit_buffer.clear();
        }
    }

    fn ensure_session(&mut self) {
        if self.timer.phase() != Phase::Work
            || !self.timer.is_running()
            || self.active_session.is_some()
        {
            return;
        }
        if let Some(db) = &self.sessions {
            match db.start(self.timer.total_secs(), &self.focus_label, self.selected_task.as_ref().map(|(id, name)| (id.as_str(), name.as_str()))) {
                Ok(id) => {
                    self.active_session = Some(id);
                    self.last_checkpoint = Instant::now();
                }
                Err(err) => {
                    self.session_error = Some(format!("Could not start saving session: {err}"))
                }
            }
        }
    }

    fn checkpoint_session(&mut self) {
        if let (Some(db), Some(id)) = (&self.sessions, self.active_session) {
            let note = if self.editing == Some(EditTarget::FocusLabel) {
                &self.edit_buffer
            } else {
                &self.focus_label
            };
            if let Err(err) = db.checkpoint(
                id,
                self.timer.elapsed_secs(),
                self.timer
                    .elapsed_secs()
                    .saturating_add(self.timer.remaining_secs()),
                note,
            ) {
                self.session_error = Some(format!("Could not save session: {err}"));
            }
        }
        self.last_checkpoint = Instant::now();
    }

    fn finish_session(&mut self, elapsed: u64, status: &str) {
        if let Some(id) = self.active_session.take() {
            self.pending_finishes
                .push((id, elapsed, self.focus_label.clone(), status.into()));
        }
        if !self.focus_label.is_empty() {
            self.previous_note = self.focus_label.clone();
        }
        self.focus_label.clear();
        self.retry_finishes();
        if let Some((id, _)) = &self.selected_task {
            let pending = self.daily_entries.iter().any(|entry| matches!(entry,
                DailyEntry::Todo { id: task_id, done: false, .. } if task_id == id
            ));
            if !pending { self.selected_task = None; }
        }
    }

    fn retry_finishes(&mut self) {
        let Some(db) = &self.sessions else {
            return;
        };
        let before = self.pending_finishes.len();
        self.pending_finishes.retain(|(id, elapsed, note, status)| {
            match db.finish(*id, *elapsed, note, status) {
                Ok(()) => false,
                Err(err) => {
                    self.session_error = Some(format!("Could not save session: {err}"));
                    true
                }
            }
        });
        if self.pending_finishes.len() < before {
            self.refresh_history();
        }
    }

    /// Dates with tasks, sessions, or today, newest first, for the History date picker.
    fn history_dates(&self) -> Vec<String> {
        let mut dates: Vec<String> = self
            .history_days
            .iter()
            .map(|(date, _)| date.clone())
            .collect();
        dates.extend(self.history.iter().map(|s| s.date().to_string()));
        dates.push(self.daily_date.clone());
        dates.sort_by(|a, b| b.cmp(a));
        dates.dedup();
        dates
    }

    fn refresh_history_days(&mut self) {
        self.history_days = storage::daily_dates().into_iter()
            .filter(|date| *date <= self.daily_date)
            .map(|date| {
                let entries = if date == self.daily_date {
                    self.daily_entries.clone()
                } else {
                    storage::load_daily(&date)
                };
                (date, entries)
            }).collect();
    }

    fn select_task(&mut self, task: Option<(String, String)>) {
        if self.active_session.is_some() { return; }
        self.selected_task = task;
        self.task_selector_open = false;
    }

    fn refresh_history(&mut self) {
        if let Some(db) = &self.sessions {
            match db.history() {
                Ok(history) => self.history = history,
                Err(err) => self.session_error = Some(format!("Could not load history: {err}")),
            }
        }
    }

    fn toggle_timer(&mut self) {
        self.advance_timer();
        self.sync_focus_note();
        self.timer.toggle();
        self.ensure_session();
        self.checkpoint_session();
    }

    fn skip_timer(&mut self) {
        self.advance_timer();
        if self.timer.phase() == Phase::Work && self.active_session.is_some() {
            self.sync_focus_note();
            self.finish_session(self.timer.elapsed_secs(), "Skipped");
            self.refresh_history();
        }
        self.timer.skip();
        self.ensure_session();
    }

    fn reset_timer(&mut self) {
        self.advance_timer();
        if self.timer.phase() == Phase::Work && self.active_session.is_some() {
            self.sync_focus_note();
            self.finish_session(self.timer.elapsed_secs(), "Stopped");
            self.refresh_history();
        }
        self.timer.reset();
    }

    fn save_settings(&self) {
        storage::save_settings(&AppSettings {
            config: self.timer.config(),
            on_top: self.on_top,
            sound_enabled: self.sound_enabled,
            sound_kind: self.sound_kind,
            custom_sound_path: self.custom_sound_path.clone(),
            global_hotkey: self.global_hotkey,
            theme: self.theme_mode,
            background: self.background,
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

    fn set_on_top(&mut self, mode: OnTopMode, window: &Window) {
        self.on_top = mode;
        self.apply_on_top(window);
        self.save_settings();
    }

    /// Apply the on-top setting for the current window mode.
    fn apply_on_top(&self, window: &Window) {
        let on_top = self.on_top == OnTopMode::All || self.window_mode != WindowMode::Full;
        topmost::set_always_on_top(window, on_top);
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

    fn set_theme_mode(&mut self, mode: ThemeMode, window: &Window) {
        self.theme_mode = mode;
        window.set_background_appearance(mode.window_background());
        self.save_settings();
    }

    fn set_background(&mut self, background: Background) {
        self.background = background;
        self.save_settings();
    }

    fn set_window_mode(
        &mut self,
        mode: WindowMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if mode != WindowMode::Full {
            self.screen = Screen::Timer;
        }
        self.window_mode = mode;
        self.apply_on_top(window);
        topmost::set_rounded_corners(window, mode != WindowMode::Full);
        self.editing = None;
        let (width, height) = match mode {
            WindowMode::Full => (FULL_WIDTH, FULL_HEIGHT),
            WindowMode::Small => (SMALL_WIDTH, SMALL_HEIGHT),
            WindowMode::Tiny => (TINY_WIDTH, TINY_HEIGHT),
        };
        let restore = mode != WindowMode::Full;
        let handle = self.window_handle;
        // Run the native resize outside the click/update borrow; see
        // `topmost::toggle_maximize_for_handle`.
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1))
                .await;
            if restore && let Some(handle) = handle {
                topmost::restore_if_maximized_for_handle(handle);
            }
            let _ = cx.update(|window, _| window.resize(size(px(width), px(height))));
            let _ = cx.update(|_, app| {
                let _ = this.update(app, |_, cx| cx.notify());
            });
        })
        .detach();
    }

    fn toggle_maximize(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(handle) = self.window_handle else {
            return;
        };
        // Run the native resize outside the click/update borrow; see
        // `topmost::toggle_maximize_for_handle`.
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(1))
                .await;
            topmost::toggle_maximize_for_handle(handle);
            let _ = cx.update(|_, app| {
                let _ = this.update(app, |_, cx| cx.notify());
            });
        })
        .detach();
    }

    fn reset_defaults(&mut self, window: &mut Window) {
        let defaults = AppSettings::default();
        self.timer.set_config(defaults.config);
        self.on_top = defaults.on_top;
        self.sound_enabled = defaults.sound_enabled;
        self.sound_kind = defaults.sound_kind;
        self.custom_sound_path = defaults.custom_sound_path;
        self.global_hotkey = defaults.global_hotkey;
        self.theme_mode = defaults.theme;
        self.background = defaults.background;
        self.show_presets = defaults.show_presets;
        self.show_nudges = defaults.show_nudges;
        self.apply_on_top(window);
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
        if let EditTarget::HistoryNote(id) = target {
            if let Some(db) = &self.sessions {
                match db.edit_note(id, &self.edit_buffer) {
                    Ok(()) => {
                        self.refresh_history();
                        self.edit_buffer.clear();
                    }
                    Err(err) => {
                        self.session_error = Some(format!("Could not save note: {err}"));
                        self.editing = Some(target);
                    }
                }
            } else {
                self.editing = Some(target);
            }
            return;
        }
        if target == EditTarget::FocusLabel {
            self.focus_label = self.edit_buffer.trim().to_string();
            self.edit_buffer.clear();
            self.checkpoint_session();
            return;
        }
        if let EditTarget::DailyLine(idx) = target {
            let text = self.edit_buffer.clone();
            self.set_daily_line_text(idx, &text);
            self.save_todo_entries();
            self.edit_buffer.clear();
            return;
        }
        if let Ok(val) = self.edit_buffer.parse::<u64>() {
            match target {
                EditTarget::Field(field) => {
                    let mut config = self.timer.config();
                    field.set_value(&mut config, val);
                    self.timer.set_config(config);
                    self.save_settings();
                }
                EditTarget::FocusLabel | EditTarget::HistoryNote(_) | EditTarget::DailyLine(_) => {}
            }
        }
        self.edit_buffer.clear();
    }

    fn todo_is_today(&self) -> bool {
        self.todo_date == self.daily_date
    }

    fn save_todo_entries(&mut self) {
        storage::save_daily(&self.todo_date, &self.todo_entries);
        if self.todo_is_today() {
            self.daily_entries = self.todo_entries.clone();
        }
    }

    fn set_todo_date(&mut self, date: String) {
        self.sync_active_daily_line();
        self.cancel_edit();
        self.todo_date = date;
        self.todo_entries = if self.todo_is_today() {
            self.daily_entries.clone()
        } else {
            storage::load_daily(&self.todo_date)
        };
        if self.todo_entries.is_empty() {
            self.todo_entries.push(DailyEntry::Todo {
                id: storage::new_task_id(),
                text: String::new(),
                done: false,
                done_at: None,
            });
        }
        let target_idx = self.todo_entries.len().saturating_sub(1);
        self.focus_daily_line(target_idx);
    }

    fn set_daily_line_text(&mut self, index: usize, text: &str) {
        let is_today = self.todo_is_today();
        if let Some(entry) = self.todo_entries.get_mut(index) {
            match entry {
                DailyEntry::Todo { id, text: t, .. } => {
                    *t = text.to_string();
                    if is_today && self.active_session.is_none() {
                        if let Some((selected_id, name)) = &mut self.selected_task {
                            if selected_id == id { *name = text.to_string(); }
                        }
                    }
                }
                DailyEntry::Note(t) => {
                    *t = text.to_string();
                }
            }
        }
    }

    fn sync_active_daily_line(&mut self) {
        if let Some(EditTarget::DailyLine(idx)) = self.editing {
            let text = self.edit_buffer.clone();
            self.set_daily_line_text(idx, &text);
            self.save_todo_entries();
        }
    }

    fn focus_daily_line(&mut self, index: usize) {
        if let Some(EditTarget::DailyLine(prev)) = self.editing {
            if prev != index {
                let text = self.edit_buffer.clone();
                self.set_daily_line_text(prev, &text);
                self.save_todo_entries();
            }
        }
        if let Some(entry) = self.todo_entries.get(index) {
            self.edit_buffer = entry.text().to_string();
            self.editing = Some(EditTarget::DailyLine(index));
        }
    }

    fn open_todo_screen(&mut self) {
        self.refresh_history();
        self.todo_date = self.daily_date.clone();
        self.todo_entries = self.daily_entries.clone();
        if self.todo_entries.is_empty() {
            self.todo_entries.push(DailyEntry::Todo {
                id: storage::new_task_id(),
                text: String::new(),
                done: false,
                done_at: None,
            });
            self.save_todo_entries();
        }
        let target_idx = self.todo_entries.len().saturating_sub(1);
        self.screen = Screen::Todo;
        self.focus_daily_line(target_idx);
    }

    fn insert_daily_todo(&mut self) {
        self.sync_active_daily_line();
        let insert_at = match self.editing {
            Some(EditTarget::DailyLine(idx)) => (idx + 1).min(self.todo_entries.len()),
            _ => self.todo_entries.len(),
        };
        self.todo_entries.insert(
            insert_at,
            DailyEntry::Todo {
                id: storage::new_task_id(),
                text: String::new(),
                done: false,
                done_at: None,
            },
        );
        self.save_todo_entries();
        self.edit_buffer.clear();
        self.editing = Some(EditTarget::DailyLine(insert_at));
    }

    fn toggle_active_daily_kind(&mut self) {
        self.sync_active_daily_line();
        let Some(EditTarget::DailyLine(idx)) = self.editing else {
            return;
        };
        if let Some(entry) = self.todo_entries.get_mut(idx) {
            let text = entry.text().to_string();
            *entry = match entry {
                DailyEntry::Todo { .. } => DailyEntry::Note(text),
                DailyEntry::Note(_) => DailyEntry::Todo {
                    id: storage::new_task_id(),
                    text,
                    done: false,
                    done_at: None,
                },
            };
            self.save_todo_entries();
        }
    }

    fn toggle_daily_todo(&mut self, index: usize) {
        self.sync_active_daily_line();
        let is_today = self.todo_is_today();
        if let Some(DailyEntry::Todo { id, done, done_at, .. }) = self.todo_entries.get_mut(index) {
            *done = !*done;
            *done_at = if *done {
                Some(storage::current_hhmm())
            } else {
                None
            };
            if is_today && *done && self.active_session.is_none()
                && self.selected_task.as_ref().is_some_and(|(selected, _)| selected == id)
            {
                self.selected_task = None;
            }
            self.save_todo_entries();
        }
    }

    fn remove_daily_entry(&mut self, index: usize) {
        if index >= self.todo_entries.len() {
            return;
        }
        self.sync_active_daily_line();
        let is_today = self.todo_is_today();
        let removed = self.todo_entries.remove(index);
        if let DailyEntry::Todo { id, .. } = removed {
            if is_today && self.active_session.is_none()
                && self.selected_task.as_ref().is_some_and(|(selected, _)| selected == &id)
            {
                self.selected_task = None;
            }
        }
        if self.todo_entries.is_empty() {
            self.todo_entries.push(DailyEntry::Todo {
                id: storage::new_task_id(),
                text: String::new(),
                done: false,
                done_at: None,
            });
        }
        self.save_todo_entries();
        let next_idx = index.min(self.todo_entries.len().saturating_sub(1));
        self.edit_buffer = self.todo_entries[next_idx].text().to_string();
        self.editing = Some(EditTarget::DailyLine(next_idx));
    }

    fn cancel_edit(&mut self) {
        let cancel_focus_note = self.editing == Some(EditTarget::FocusLabel);
        self.editing = None;
        self.edit_buffer.clear();
        if cancel_focus_note {
            self.checkpoint_session();
        }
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
                        let next_is_todo =
                            matches!(self.todo_entries.get(idx), Some(DailyEntry::Todo { .. }));
                        let new_entry = if next_is_todo {
                            DailyEntry::Todo {
                                id: storage::new_task_id(),
                                text: String::new(),
                                done: false,
                                done_at: None,
                            }
                        } else {
                            DailyEntry::Note(String::new())
                        };
                        let insert_at = (idx + 1).min(self.todo_entries.len());
                        self.todo_entries.insert(insert_at, new_entry);
                        self.save_todo_entries();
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
                        if idx + 1 < self.todo_entries.len() {
                            self.focus_daily_line(idx + 1);
                        }
                    }
                    "backspace" => {
                        if self.edit_buffer.is_empty() {
                            if matches!(self.todo_entries.get(idx), Some(DailyEntry::Todo { .. }))
                            {
                                self.todo_entries[idx] = DailyEntry::Note(String::new());
                                self.save_todo_entries();
                            } else if self.todo_entries.len() > 1 {
                                self.todo_entries.remove(idx);
                                self.save_todo_entries();
                                let prev = idx.saturating_sub(1);
                                self.edit_buffer = self.todo_entries[prev].text().to_string();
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
                        if matches!(self.todo_entries.get(idx), Some(DailyEntry::Note(_))) {
                            if let Some(rest) = self.edit_buffer.strip_prefix("- [ ] ") {
                                let rest = rest.to_string();
                                self.todo_entries[idx] = DailyEntry::Todo {
                                    id: storage::new_task_id(),
                                    text: rest.clone(),
                                    done: false,
                                    done_at: None,
                                };
                                self.edit_buffer = rest;
                            } else if self.edit_buffer == "- " {
                                self.todo_entries[idx] = DailyEntry::Todo {
                                    id: storage::new_task_id(),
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
                "enter"
                    if event.keystroke.modifiers.shift
                        && matches!(
                            target,
                            EditTarget::FocusLabel | EditTarget::HistoryNote(_)
                        ) =>
                {
                    if self.edit_buffer.chars().count() < 2000 {
                        self.edit_buffer.push('\n');
                    }
                }
                "enter" => self.commit_edit(),
                "escape" => self.cancel_edit(),
                "backspace" => {
                    if ctrl {
                        pop_word(&mut self.edit_buffer);
                    } else {
                        self.edit_buffer.pop();
                    }
                }
                _ if matches!(target, EditTarget::FocusLabel | EditTarget::HistoryNote(_)) => {
                    let limit = if target == EditTarget::FocusLabel {
                        2000
                    } else if matches!(target, EditTarget::HistoryNote(_)) {
                        2000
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
            let mode = if self.window_mode == WindowMode::Full {
                WindowMode::Small
            } else {
                WindowMode::Full
            };
            self.set_window_mode(mode, window, cx);
            cx.notify();
            return;
        }
        match key {
            "space" if self.screen == Screen::Timer => {
                self.toggle_timer();
                cx.notify();
            }
            "s" if self.screen == Screen::Timer => {
                self.skip_timer();
                cx.notify();
            }
            "r" if self.screen == Screen::Timer => {
                self.reset_timer();
                cx.notify();
            }
            "escape" => {
                if self.window_mode != WindowMode::Full {
                    self.set_window_mode(WindowMode::Full, window, cx);
                } else if self.screen != Screen::Timer {
                    self.screen = Screen::Timer;
                }
                cx.notify();
            }
            _ => {}
        }
    }

    fn alert(&self, finished: Phase) {
        let (title, text) = ui::alert_text(finished, self.timer.phase(), self.timer.is_running());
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
        let maximized = topmost::is_maximized(window);
        let content = match self.window_mode {
            WindowMode::Small => self.small_view(cx, theme).into_any_element(),
            WindowMode::Tiny => self.tiny_view(cx, theme).into_any_element(),
            WindowMode::Full => {
                let page = match self.screen {
                    Screen::Timer => self.timer_view(cx, theme, maximized).into_any_element(),
                    Screen::Todo => self.todo_view(cx, theme).into_any_element(),
                    Screen::Config => self.config_view(cx, theme).into_any_element(),
                    Screen::Settings => self.settings_view(cx, theme).into_any_element(),
                    Screen::History => self.history_view(cx, theme).into_any_element(),
                };
                if maximized {
                    let inner_w = if self.screen == Screen::Config {
                        px(FULL_WIDTH)
                    } else {
                        px(640.0)
                    };
                    div()
                        .size_full()
                        .flex()
                        .justify_center()
                        .child(div().w(inner_w).h_full().child(page))
                        .into_any_element()
                } else {
                    page
                }
            }
        };
        let root = div().relative().size_full().bg(theme.background);
        // Compact windows have rounded corners from Windows; clip the picture to them.
        let root = if self.window_mode != WindowMode::Full {
            root.rounded(ui::style::RADIUS_LG).overflow_hidden()
        } else {
            root
        };
        let root = if self.theme_mode == ThemeMode::Dark {
            root.child(
                gpui::img(theme::background_image(self.background))
                    .absolute()
                    .inset_0()
                    .size_full()
                    .object_fit(gpui::ObjectFit::Fill),
            )
        } else {
            root
        };
        root.on_mouse_up(
            MouseButton::Left,
            cx.listener(|view, _, _, _| {
                view.finish_slider_drag();
            }),
        )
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
            let window_background = initial_settings.theme.window_background();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: None,
                    window_background,
                    ..Default::default()
                },
                move |window, cx| {
                    topmost::disable_snap_and_resize(window);
                    // The window starts in Full mode.
                    topmost::set_always_on_top(window, initial_settings.on_top == OnTopMode::All);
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
