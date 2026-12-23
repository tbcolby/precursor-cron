//! Screen state machine. The shell maps device keys to `Key`, calls
//! [`CronApp::on_key`], and draws what the fields say.

use crate::describe::{describe, field_labels};
use crate::expr::{parse, CronExpr};
use crate::next::DateTime;
use crate::samples::{REFERENCE, SAMPLES};
use precursor_appkit_core::date::{YearMonth, MAX_YEAR, MIN_YEAR};
use precursor_appkit_core::keys::Key;
use precursor_appkit_core::layout::ListState;
use precursor_appkit_core::text::TextField;

/// How many upcoming fire times the result screen lists.
pub const FIRES_SHOWN: usize = 5;
/// What Enter explains when nothing is typed.
pub const EXAMPLE: &str = "30 9 * * mon-fri";
/// Longest expression accepted.
pub const MAX_INPUT: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Input,
    Result,
    /// Typing a start time for the preview.
    StartTime,
    Samples,
    Reference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Stay,
    Leave,
}

pub struct CronApp {
    pub screen: Screen,
    pub input: TextField,
    pub error: Option<String>,
    pub parsed: Option<CronExpr>,
    /// Device clock, when it is set.
    pub now: Option<DateTime>,
    /// Start time typed by the user; overrides the clock.
    pub custom_start: Option<DateTime>,
    pub start_input: TextField,
    pub start_error: Option<String>,
    pub fires: Vec<DateTime>,
    /// The month the calendar shows; None for that of the first fire.
    month: Option<YearMonth>,
    pub samples: ListState,
    pub sample_rows: usize,
    pub ref_scroll: usize,
    pub ref_rows: usize,
}

impl Default for CronApp {
    fn default() -> Self { Self::new() }
}

impl CronApp {
    pub fn new() -> Self {
        Self {
            screen: Screen::Input,
            input: TextField::with_max(MAX_INPUT),
            error: None,
            parsed: None,
            now: None,
            custom_start: None,
            start_input: TextField::with_max(16),
            start_error: None,
            fires: Vec::new(),
            month: None,
            samples: ListState::default(),
            sample_rows: 1,
            ref_scroll: 0,
            ref_rows: 10,
        }
    }

    /// Update the device clock (call on start and on foreground).
    pub fn set_now(&mut self, now: Option<DateTime>) {
        self.now = now;
        self.recompute();
    }

    /// The time upcoming fires are computed from, if there is one.
    pub fn start(&self) -> Option<DateTime> { self.custom_start.or(self.now) }

    /// What the text in the field means so far, once it is a whole expression.
    pub fn live(&self) -> Option<String> { parse(self.input.as_str()).ok().as_ref().map(describe) }

    pub fn description(&self) -> Option<String> { self.parsed.as_ref().map(describe) }

    pub fn labels(&self) -> Option<[(&'static str, String); 5]> { self.parsed.as_ref().map(field_labels) }

    /// The month on the calendar.
    pub fn month(&self) -> Option<YearMonth> { self.month.or_else(|| self.fires.first().copied().or(self.start()).map(|t| t.date.year_month())) }

    /// The next fire from now for the text so far, once it is a whole expression.
    pub fn live_next(&self) -> Option<DateTime> { parse(self.input.as_str()).ok()?.next_after(self.start()?) }

    /// Which of the five fields the cursor is in.
    pub fn field_at_cursor(&self) -> Option<usize> {
        let text: Vec<char> = self.input.as_str().chars().take(self.input.cursor()).collect();
        if self.input.as_str().trim_start().starts_with('@') {
            return None;
        }
        // A field is started by a character after a space.
        let started = (0..text.len()).filter(|&i| text[i] != ' ' && (i == 0 || text[i - 1] == ' ')).count();
        let between = text.last().is_none_or(|c| *c == ' ');
        Some(started + between as usize - 1).filter(|&f| f < 5)
    }

    pub fn recompute(&mut self) {
        self.month = None;
        self.fires = match (&self.parsed, self.start()) {
            (Some(e), Some(s)) => e.next_n(s, FIRES_SHOWN),
            _ => Vec::new(),
        };
    }

    /// True when the expression is valid and a start time exists but it never fires.
    pub fn never_fires(&self) -> bool { self.parsed.is_some() && self.start().is_some() && self.fires.is_empty() }

    fn submit(&mut self, text: &str) {
        let text = if text.trim().is_empty() {
            self.input.set(EXAMPLE);
            EXAMPLE
        } else {
            text
        };
        match parse(text) {
            Ok(e) => {
                self.parsed = Some(e);
                self.error = None;
                self.screen = Screen::Result;
                self.recompute();
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn max_ref_scroll(&self) -> usize { REFERENCE.len().saturating_sub(self.ref_rows) }

    pub fn on_key(&mut self, key: Key) -> Action {
        match self.screen {
            Screen::Input => self.key_input(key),
            Screen::Result => self.key_result(key),
            Screen::StartTime => self.key_start(key),
            Screen::Samples => self.key_samples(key),
            Screen::Reference => self.key_reference(key),
        }
    }

    fn key_input(&mut self, key: Key) -> Action {
        match key {
            Key::F(4) => return Action::Leave,
            Key::Backspace => {
                if self.input.is_empty() {
                    return Action::Leave;
                }
                self.input.backspace();
                self.error = None;
            }
            Key::Enter => {
                let text = self.input.as_str().to_string();
                self.submit(&text);
            }
            Key::F(1) => self.screen = Screen::Samples,
            Key::F(2) => self.screen = Screen::Reference,
            Key::F(3) => {
                self.input.clear();
                self.error = None;
            }
            Key::Left => self.input.left(),
            Key::Right => self.input.right(),
            Key::Char(c) if c.is_ascii_graphic() || c == ' ' => {
                if self.input.insert(c) {
                    self.error = None;
                }
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_result(&mut self, key: Key) -> Action {
        match key {
            Key::F(4) => return Action::Leave,
            Key::Backspace | Key::Enter => self.screen = Screen::Input,
            Key::Left => self.month = self.month().map(|m| if m.year == MIN_YEAR && m.month == 1 { m } else { m.prev() }),
            Key::Right => self.month = self.month().map(|m| if m.year == MAX_YEAR && m.month == 12 { m } else { m.next() }),
            Key::F(1) => self.screen = Screen::Samples,
            Key::F(2) => self.screen = Screen::Reference,
            Key::F(3) => {
                let text = self.start().map(|s| s.to_string()).unwrap_or_default();
                self.start_input.set(&text);
                self.start_error = None;
                self.screen = Screen::StartTime;
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_start(&mut self, key: Key) -> Action {
        match key {
            Key::F(4) => self.screen = Screen::Result,
            Key::Backspace => {
                if self.start_input.is_empty() {
                    self.screen = Screen::Result;
                } else {
                    self.start_input.backspace();
                    self.start_error = None;
                }
            }
            Key::Enter => {
                let text = self.start_input.as_str().trim().to_string();
                if text.is_empty() {
                    // Empty means "use the clock again".
                    self.custom_start = None;
                    self.recompute();
                    self.screen = Screen::Result;
                } else {
                    match DateTime::parse(&text) {
                        Some(t) => {
                            self.custom_start = Some(t);
                            self.recompute();
                            self.screen = Screen::Result;
                        }
                        None => self.start_error = Some("Use YYYY-MM-DD HH:MM".into()),
                    }
                }
            }
            Key::Left => self.start_input.left(),
            Key::Right => self.start_input.right(),
            Key::F(3) => self.start_input.clear(),
            Key::Char(c) if c.is_ascii_digit() || c == '-' || c == ':' || c == ' ' => {
                if self.start_input.insert(c) {
                    self.start_error = None;
                }
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_samples(&mut self, key: Key) -> Action {
        match key {
            Key::F(4) | Key::Backspace | Key::Left => self.screen = Screen::Input,
            Key::Up => self.samples.step(-1, SAMPLES.len(), self.sample_rows),
            Key::Down => self.samples.step(1, SAMPLES.len(), self.sample_rows),
            Key::Enter => {
                let expr = SAMPLES[self.samples.selected.min(SAMPLES.len() - 1)].expr;
                self.input.set(expr);
                self.submit(expr);
                if self.error.is_some() {
                    self.screen = Screen::Input;
                }
            }
            _ => {}
        }
        Action::Stay
    }

    fn key_reference(&mut self, key: Key) -> Action {
        match key {
            Key::F(4) | Key::Backspace | Key::Left => self.screen = Screen::Input,
            Key::Up => self.ref_scroll = self.ref_scroll.saturating_sub(1),
            Key::Down => self.ref_scroll = (self.ref_scroll + 1).min(self.max_ref_scroll()),
            _ => {}
        }
        Action::Stay
    }
}
