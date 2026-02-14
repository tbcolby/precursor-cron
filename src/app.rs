//! State machine for Cron Scheduler.
//! States: ExprInput, Parsed, Samples, Reference

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use crate::cron::{self, CronExpr, SAMPLES};

const KEY_UP: char = '\u{F700}';
const KEY_DOWN: char = '\u{F701}';
const KEY_LEFT: char = '\u{F702}';
const KEY_RIGHT: char = '\u{F703}';
const KEY_ENTER: char = '\u{000D}';
const KEY_BACKSPACE: char = '\u{0008}';
const KEY_MENU: char = '\u{2234}';

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AppState { ExprInput, Parsed, Samples, Reference }

pub struct CronApp {
    pub state: AppState,
    pub needs_redraw: bool,
    pub input: String,
    pub parsed: Option<CronExpr>,
    pub parse_error: Option<&'static str>,
    pub sample_cursor: usize,
    pub ref_scroll: usize,
}

impl CronApp {
    pub fn new() -> Self {
        Self {
            state: AppState::ExprInput,
            needs_redraw: true,
            input: String::new(),
            parsed: None,
            parse_error: None,
            sample_cursor: 0,
            ref_scroll: 0,
        }
    }

    pub fn handle_key(&mut self, key: char) -> bool {
        self.needs_redraw = true;
        match self.state {
            AppState::ExprInput => self.key_input(key),
            AppState::Parsed => self.key_parsed(key),
            AppState::Samples => self.key_samples(key),
            AppState::Reference => self.key_ref(key),
        }
    }

    fn key_input(&mut self, key: char) -> bool {
        match key {
            KEY_MENU => return false,
            KEY_ENTER => {
                if self.input.is_empty() { return true; }
                match cron::parse(&self.input) {
                    Ok(expr) => { self.parsed = Some(expr); self.parse_error = None; self.state = AppState::Parsed; }
                    Err(e) => { self.parse_error = Some(cron::error_message(&e)); }
                }
            }
            KEY_BACKSPACE => { self.input.pop(); self.parse_error = None; }
            's' | 'S' => { self.sample_cursor = 0; self.state = AppState::Samples; }
            'r' | 'R' => { self.ref_scroll = 0; self.state = AppState::Reference; }
            c if c.is_ascii_graphic() || c == ' ' => {
                if self.input.len() < 40 { self.input.push(c); self.parse_error = None; }
            }
            _ => {}
        }
        true
    }

    fn key_parsed(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::ExprInput; }
            's' | 'S' => { self.sample_cursor = 0; self.state = AppState::Samples; }
            _ => {}
        }
        true
    }

    fn key_samples(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::ExprInput; }
            KEY_UP => { if self.sample_cursor > 0 { self.sample_cursor -= 1; } }
            KEY_DOWN => { if self.sample_cursor < SAMPLES.len() - 1 { self.sample_cursor += 1; } }
            KEY_ENTER => {
                let sample = SAMPLES[self.sample_cursor].expr;
                self.input = String::from(sample);
                match cron::parse(sample) {
                    Ok(expr) => { self.parsed = Some(expr); self.parse_error = None; self.state = AppState::Parsed; }
                    Err(e) => { self.parse_error = Some(cron::error_message(&e)); self.state = AppState::ExprInput; }
                }
            }
            _ => {}
        }
        true
    }

    fn key_ref(&mut self, key: char) -> bool {
        match key {
            KEY_MENU | KEY_LEFT => { self.state = AppState::ExprInput; }
            KEY_UP => { if self.ref_scroll > 0 { self.ref_scroll -= 1; } }
            KEY_DOWN => { if self.ref_scroll < 12 { self.ref_scroll += 1; } }
            _ => {}
        }
        true
    }
}
