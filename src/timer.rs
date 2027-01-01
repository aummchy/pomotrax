//! Timer state logic, with no UI code, so it can be tested on its own.

use std::time::{Duration, Instant};

pub const DEFAULT_WORK_SECS: u64 = 30 * 60;
pub const DEFAULT_SHORT_BREAK_SECS: u64 = 1 * 60;
pub const DEFAULT_LONG_BREAK_SECS: u64 = 15 * 60;
pub const DEFAULT_LONG_BREAK_AFTER: u32 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Work,
    ShortBreak,
    LongBreak,
}

impl Phase {
    pub fn label(self) -> &'static str {
        match self {
            Phase::Work => "Work",
            Phase::ShortBreak => "Short break",
            Phase::LongBreak => "Long break",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimerConfig {
    pub work_secs: u64,
    pub short_break_secs: u64,
    pub long_break_secs: u64,
    pub long_break_after: u32,
    pub auto_start: bool,
}

impl Default for TimerConfig {
    fn default() -> Self {
        Self {
            work_secs: DEFAULT_WORK_SECS,
            short_break_secs: DEFAULT_SHORT_BREAK_SECS,
            long_break_secs: DEFAULT_LONG_BREAK_SECS,
            long_break_after: DEFAULT_LONG_BREAK_AFTER,
            auto_start: true,
        }
    }
}

#[derive(Debug)]
pub struct Timer {
    config: TimerConfig,
    phase: Phase,
    remaining_secs: u64,
    phase_total_secs: u64,
    running: bool,
    last_tick: Option<Instant>,
    paused_elapsed: Duration,
    work_periods_done: u32,
    phase_elapsed: u64,
}

impl Timer {
    pub fn new(config: TimerConfig) -> Self {
        Self {
            config,
            phase: Phase::Work,
            remaining_secs: config.work_secs,
            phase_total_secs: config.work_secs,
            running: false,
            last_tick: None,
            paused_elapsed: Duration::ZERO,
            work_periods_done: 0,
            phase_elapsed: 0,
        }
    }

    pub fn config(&self) -> TimerConfig {
        self.config
    }

    /// Replace the settings.
    /// If the current period has not started, the new length shows at once.
    /// Otherwise the new length applies to the next period.
    pub fn set_config(&mut self, config: TimerConfig) {
        let at_full_length = !self.running && self.remaining_secs == self.phase_secs();
        self.config = config;
        if at_full_length {
            self.remaining_secs = self.phase_secs();
            self.phase_total_secs = self.remaining_secs;
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Length of the current period at its start (for the progress ring).
    pub fn total_secs(&self) -> u64 {
        self.phase_total_secs
    }

    pub fn elapsed_secs(&self) -> u64 {
        self.phase_elapsed
    }

    pub fn restore_work(&mut self, planned: u64, elapsed: u64) {
        self.phase = Phase::Work;
        self.phase_total_secs = planned.max(elapsed.saturating_add(1));
        self.remaining_secs = self.phase_total_secs - elapsed;
        self.phase_elapsed = elapsed;
        self.running = false;
        self.last_tick = None;
        self.paused_elapsed = Duration::ZERO;
    }

    /// Fraction of the current period that has elapsed, from 0.0 to 1.0.
    pub fn progress(&self) -> f32 {
        let total = self.total_secs().max(1) as f32;
        (1.0 - self.remaining_secs as f32 / total).clamp(0.0, 1.0)
    }

    pub fn remaining_secs(&self) -> u64 {
        self.remaining_secs
    }

    pub fn is_running(&self) -> bool {
        self.running
    }

    pub fn work_periods_done(&self) -> u32 {
        self.work_periods_done
    }

    pub fn start(&mut self) {
        self.start_at(Instant::now());
    }

    fn start_at(&mut self, now: Instant) {
        // An empty period must finish first, so do not start it again.
        if self.remaining_secs > 0 && !self.running {
            self.running = true;
            self.last_tick = Some(now.checked_sub(self.paused_elapsed).unwrap_or(now));
            self.paused_elapsed = Duration::ZERO;
        }
    }

    pub fn pause(&mut self) {
        self.pause_at(Instant::now());
    }

    fn pause_at(&mut self, now: Instant) {
        if let Some(previous) = self.last_tick {
            self.paused_elapsed = now.saturating_duration_since(previous);
        }
        self.running = false;
        self.last_tick = None;
    }

    pub fn toggle(&mut self) {
        if self.running {
            self.pause();
        } else {
            self.start();
        }
    }

    /// Advance from the time Start was pressed, retaining fractional seconds
    /// between polls. Return every completed phase after a delayed update.
    pub fn poll_at(&mut self, now: Instant) -> Vec<(Phase, u64)> {
        let mut finished = Vec::new();
        let Some(previous) = self.last_tick.filter(|_| self.running) else {
            return finished;
        };
        let mut elapsed = now.saturating_duration_since(previous).as_secs();
        if elapsed == 0 {
            return finished;
        }
        self.last_tick = Some(previous + Duration::from_secs(elapsed));
        while self.running && self.remaining_secs > 0 && elapsed >= self.remaining_secs {
            elapsed -= self.remaining_secs;
            let total = self.total_secs();
            if let Some(phase) = self.tick(self.remaining_secs) {
                finished.push((phase, total));
            }
        }
        if self.remaining_secs == 0 {
            self.running = false;
        }
        if self.running && elapsed > 0 {
            self.tick(elapsed);
        }
        if !self.running {
            self.last_tick = None;
        }
        finished
    }

    /// Move the clock forward. Does nothing while paused.
    /// Returns the phase that just finished, if any.
    pub fn tick(&mut self, secs: u64) -> Option<Phase> {
        if !self.running {
            return None;
        }
        self.phase_elapsed = self
            .phase_elapsed
            .saturating_add(secs.min(self.remaining_secs));
        match self.remaining_secs.checked_sub(secs) {
            Some(left) if left > 0 => {
                self.remaining_secs = left;
                None
            }
            _ => {
                let finished = self.phase;
                self.finish_phase();
                Some(finished)
            }
        }
    }

    /// Move to the next phase now. A skipped work period does not count as
    /// done. The running state stays the same.
    pub fn skip(&mut self) {
        self.skip_at(Instant::now());
    }

    fn skip_at(&mut self, now: Instant) {
        self.phase = match self.phase {
            Phase::Work => Phase::ShortBreak,
            Phase::ShortBreak | Phase::LongBreak => Phase::Work,
        };
        self.remaining_secs = self.phase_secs();
        self.phase_total_secs = self.remaining_secs;
        self.phase_elapsed = 0;
        self.paused_elapsed = Duration::ZERO;
        if self.running {
            self.last_tick = Some(now);
        }
    }

    /// Pause and restore the current phase to its full length.
    pub fn reset(&mut self) {
        self.running = false;
        self.last_tick = None;
        self.paused_elapsed = Duration::ZERO;
        self.remaining_secs = self.phase_secs();
        self.phase_total_secs = self.remaining_secs;
        self.phase_elapsed = 0;
    }

    /// Nudge the remaining time by `delta_mins` (at least 1 minute remaining).
    pub fn adjust_remaining_mins(&mut self, delta_mins: i64) {
        let max_secs = match self.phase {
            Phase::Work => 180 * 60,
            Phase::ShortBreak => 60 * 60,
            Phase::LongBreak => 90 * 60,
        };
        let next = (self.remaining_secs as i64 + delta_mins * 60).clamp(60, max_secs) as u64;
        self.remaining_secs = next;
        if self.remaining_secs > self.phase_total_secs {
            self.phase_total_secs = self.remaining_secs;
        }
    }

    fn finish_phase(&mut self) {
        if self.phase == Phase::Work {
            self.work_periods_done += 1;
        }
        self.phase = self.next_phase();
        self.remaining_secs = self.phase_secs();
        self.phase_total_secs = self.remaining_secs;
        self.phase_elapsed = 0;
        self.running = self.config.auto_start;
    }

    fn next_phase(&self) -> Phase {
        match self.phase {
            Phase::Work => {
                let every = self.config.long_break_after.max(1);
                // Only a completed work period can unlock a long break. A skip
                // at the start must not jump to a long break at count 0.
                if self.work_periods_done > 0 && self.work_periods_done % every == 0 {
                    Phase::LongBreak
                } else {
                    Phase::ShortBreak
                }
            }
            Phase::ShortBreak | Phase::LongBreak => Phase::Work,
        }
    }

    fn phase_secs(&self) -> u64 {
        match self.phase {
            Phase::Work => self.config.work_secs,
            Phase::ShortBreak => self.config.short_break_secs,
            Phase::LongBreak => self.config.long_break_secs,
        }
    }

    pub fn formatted_remaining(&self) -> String {
        let mins = self.remaining_secs / 60;
        let secs = self.remaining_secs % 60;
        format!("{mins:02}:{secs:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finish_current_phase(timer: &mut Timer) {
        timer.start();
        let _ = timer.tick(timer.remaining_secs());
    }

    #[test]
    fn clock_counts_from_start_without_waiting_for_first_poll() {
        let mut timer = Timer::new(TimerConfig::default());
        let start = Instant::now();
        timer.start_at(start);
        assert!(timer.poll_at(start + Duration::from_millis(900)).is_empty());
        assert_eq!(timer.remaining_secs(), 1800);
        assert!(timer.poll_at(start + Duration::from_secs(1)).is_empty());
        assert_eq!(timer.remaining_secs(), 1799);
        timer.poll_at(start + Duration::from_millis(2500));
        timer.poll_at(start + Duration::from_secs(3));
        assert_eq!(timer.remaining_secs(), 1797);
    }

    #[test]
    fn paused_time_does_not_count_and_resume_restarts_clock() {
        let mut timer = Timer::new(TimerConfig::default());
        let start = Instant::now();
        timer.start_at(start);
        timer.poll_at(start + Duration::from_secs(2));
        timer.pause_at(start + Duration::from_secs(2));
        timer.poll_at(start + Duration::from_secs(30));
        assert_eq!(timer.remaining_secs(), 1798);
        timer.start_at(start + Duration::from_secs(30));
        timer.poll_at(start + Duration::from_secs(31));
        assert_eq!(timer.remaining_secs(), 1797);
    }

    #[test]
    fn pause_preserves_fractional_seconds() {
        let mut timer = Timer::new(TimerConfig::default());
        let start = Instant::now();
        timer.start_at(start);
        timer.poll_at(start + Duration::from_millis(600));
        timer.pause_at(start + Duration::from_millis(600));
        timer.start_at(start + Duration::from_secs(10));
        timer.poll_at(start + Duration::from_millis(10_400));
        assert_eq!(timer.remaining_secs(), 1799);
    }

    #[test]
    fn skip_and_reset_do_not_reuse_old_tick_time() {
        let mut timer = Timer::new(TimerConfig::default());
        let start = Instant::now();
        timer.start_at(start);
        timer.skip_at(start + Duration::from_secs(10));
        timer.poll_at(start + Duration::from_secs(11));
        assert_eq!(timer.phase(), Phase::ShortBreak);
        assert_eq!(timer.remaining_secs(), 59);
        timer.reset();
        timer.poll_at(start + Duration::from_secs(30));
        assert_eq!(timer.remaining_secs(), 60);
        assert!(!timer.is_running());
    }

    #[test]
    fn delayed_poll_carries_time_across_auto_started_phases() {
        let config = TimerConfig {
            work_secs: 3,
            short_break_secs: 2,
            ..TimerConfig::default()
        };
        let mut timer = Timer::new(config);
        let start = Instant::now();
        timer.start_at(start);
        assert_eq!(
            timer.poll_at(start + Duration::from_secs(6)),
            vec![(Phase::Work, 3), (Phase::ShortBreak, 2)]
        );
        assert_eq!(timer.phase(), Phase::Work);
        assert_eq!(timer.remaining_secs(), 2);
        assert_eq!(timer.work_periods_done(), 1);
    }

    #[test]
    fn delayed_poll_stops_at_boundary_when_auto_start_is_off() {
        let config = TimerConfig {
            work_secs: 3,
            auto_start: false,
            ..TimerConfig::default()
        };
        let mut timer = Timer::new(config);
        let start = Instant::now();
        timer.start_at(start);
        assert_eq!(
            timer.poll_at(start + Duration::from_secs(20)),
            vec![(Phase::Work, 3)]
        );
        assert_eq!(timer.remaining_secs(), 60);
        assert!(!timer.is_running());
    }

    #[test]
    fn skipping_work_does_not_repeat_a_long_break() {
        let mut timer = Timer::new(TimerConfig::default());
        for _ in 0..4 {
            finish_current_phase(&mut timer);
            finish_current_phase(&mut timer);
        }
        timer.skip();
        assert_eq!(timer.phase(), Phase::ShortBreak);
        assert_eq!(timer.work_periods_done(), 4);
    }

    #[test]
    fn starts_paused_on_work_with_default_lengths() {
        let timer = Timer::new(TimerConfig::default());
        assert_eq!(timer.phase(), Phase::Work);
        assert_eq!(timer.remaining_secs(), 30 * 60);
        assert!(!timer.is_running());
    }

    #[test]
    fn tick_does_nothing_while_paused() {
        let mut timer = Timer::new(TimerConfig::default());
        let _ = timer.tick(5);
        assert_eq!(timer.remaining_secs(), 30 * 60);
    }

    #[test]
    fn start_counts_down_and_pause_holds() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.start();
        let _ = timer.tick(10);
        assert_eq!(timer.remaining_secs(), 30 * 60 - 10);
        timer.pause();
        let _ = timer.tick(10);
        assert_eq!(timer.remaining_secs(), 30 * 60 - 10);
    }

    #[test]
    fn work_finishes_into_short_break_and_auto_starts() {
        let mut timer = Timer::new(TimerConfig::default());
        finish_current_phase(&mut timer);
        assert_eq!(timer.phase(), Phase::ShortBreak);
        assert_eq!(timer.remaining_secs(), 60);
        assert_eq!(timer.work_periods_done(), 1);
        assert!(timer.is_running());
    }

    #[test]
    fn no_auto_start_waits_for_the_user() {
        let config = TimerConfig {
            auto_start: false,
            ..TimerConfig::default()
        };
        let mut timer = Timer::new(config);
        finish_current_phase(&mut timer);
        assert_eq!(timer.phase(), Phase::ShortBreak);
        assert!(!timer.is_running());
    }

    #[test]
    fn long_break_comes_after_four_work_periods() {
        let mut timer = Timer::new(TimerConfig::default());
        for done in 1..=4 {
            finish_current_phase(&mut timer); // work ends
            assert_eq!(timer.work_periods_done(), done);
            if done == 4 {
                assert_eq!(timer.phase(), Phase::LongBreak);
                assert_eq!(timer.remaining_secs(), 15 * 60);
            } else {
                assert_eq!(timer.phase(), Phase::ShortBreak);
                assert_eq!(timer.remaining_secs(), 60);
            }
            finish_current_phase(&mut timer); // break ends
            assert_eq!(timer.phase(), Phase::Work);
            assert_eq!(timer.remaining_secs(), 30 * 60);
        }
    }

    #[test]
    fn skip_does_not_count_the_work_period() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.skip();
        assert_eq!(timer.phase(), Phase::ShortBreak);
        assert_eq!(timer.remaining_secs(), 60);
        assert_eq!(timer.work_periods_done(), 0);
        assert!(!timer.is_running());

        timer.skip();
        assert_eq!(timer.phase(), Phase::Work);
        assert_eq!(timer.remaining_secs(), 30 * 60);
    }

    #[test]
    fn skip_keeps_the_running_state() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.start();
        timer.skip();
        assert!(timer.is_running());
    }

    #[test]
    fn new_length_shows_at_once_before_start() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.set_config(TimerConfig {
            work_secs: 25 * 60,
            ..TimerConfig::default()
        });
        assert_eq!(timer.remaining_secs(), 25 * 60);
    }

    #[test]
    fn new_length_keeps_the_clock_while_running() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.start();
        let _ = timer.tick(60);
        let auto_start = false;
        timer.set_config(TimerConfig {
            work_secs: 25 * 60,
            auto_start,
            ..TimerConfig::default()
        });
        assert_eq!(timer.remaining_secs(), 30 * 60 - 60);
        finish_current_phase(&mut timer);
        assert!(!timer.is_running()); // the new auto_start setting is used
        assert_eq!(timer.phase(), Phase::ShortBreak);
    }

    #[test]
    fn tick_reports_the_finished_phase() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.start();
        assert_eq!(timer.tick(1), None);
        assert_eq!(timer.tick(timer.remaining_secs()), Some(Phase::Work));
        assert_eq!(timer.tick(1), None);
        assert_eq!(timer.tick(timer.remaining_secs()), Some(Phase::ShortBreak));
    }

    #[test]
    fn paused_or_skipped_period_does_not_report_a_finish() {
        let mut timer = Timer::new(TimerConfig::default());
        assert_eq!(timer.tick(30 * 60), None); // paused
        timer.start();
        timer.skip(); // work period skipped, so only the break can finish
        assert_eq!(timer.tick(60), Some(Phase::ShortBreak));
    }

    #[test]
    fn progress_tracks_the_current_period() {
        let mut timer = Timer::new(TimerConfig::default());
        assert_eq!(timer.total_secs(), 30 * 60);
        assert_eq!(timer.progress(), 0.0);
        timer.start();
        let _ = timer.tick(15 * 60);
        assert!((timer.progress() - 0.5).abs() < 0.001);
        let _ = timer.tick(timer.remaining_secs());
        assert_eq!(timer.total_secs(), 60);
        assert_eq!(timer.progress(), 0.0);
    }

    #[test]
    fn new_length_updates_total_before_start() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.set_config(TimerConfig {
            work_secs: 25 * 60,
            ..TimerConfig::default()
        });
        assert_eq!(timer.total_secs(), 25 * 60);
        timer.skip();
        assert_eq!(timer.total_secs(), 60);
    }

    #[test]
    fn formats_minutes_and_seconds() {
        let mut timer = Timer::new(TimerConfig::default());
        assert_eq!(timer.formatted_remaining(), "30:00");
        timer.start();
        let _ = timer.tick(29 * 60 + 30);
        assert_eq!(timer.formatted_remaining(), "00:30");
    }

    #[test]
    fn reset_pauses_and_restores_full_phase_length() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.start();
        let _ = timer.tick(120);
        timer.reset();
        assert!(!timer.is_running());
        assert_eq!(timer.phase(), Phase::Work);
        assert_eq!(timer.remaining_secs(), 30 * 60);
    }

    #[test]
    fn adjust_remaining_mins_clamps_and_updates_total() {
        let mut timer = Timer::new(TimerConfig::default());
        timer.adjust_remaining_mins(5);
        assert_eq!(timer.remaining_secs(), 35 * 60);
        assert_eq!(timer.total_secs(), 35 * 60);
        timer.adjust_remaining_mins(-100);
        assert_eq!(timer.remaining_secs(), 60);
    }
}
