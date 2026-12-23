//! Drawing for Cron Explainer. Rules, parsing and next-fire maths are in
//! `cron-core`; this file reads the clock, maps nothing but draws.

use cron_core::samples::{REFERENCE, SAMPLES};
use cron_core::{CronApp, DateTime, Screen as View};
use gam::menu::Point;
use gam::GlyphStyle;
use precursor_appkit::screen::Screen;

pub use cron_core::Action;
pub use precursor_appkit::keys::Key;

const MARGIN: isize = 8;

/// Which field is which, under the input line.
const FIELDS: [&str; 6] = [
    "* * * * *",
    "| | | | +- weekday 0-7, sun-sat",
    "| | | +--- month 1-12, jan-dec",
    "| | +----- day 1-31",
    "| +------- hour 0-23",
    "+--------- minute 0-59",
];

pub struct App {
    screen: Screen,
    core: CronApp,
    clock: llio::LocalTime,
}

impl App {
    pub fn new(screen: Screen) -> Self {
        let mut app = Self { screen, core: CronApp::new(), clock: llio::LocalTime::new() };
        app.refresh_clock();
        app
    }

    pub fn screen(&self) -> &Screen { &self.screen }

    /// Re-read the clock: it may have been set or have moved on while the app
    /// was in the background. `None` means the clock is not set.
    fn refresh_clock(&mut self) {
        let now = self.clock.get_local_time_ms().map(DateTime::from_epoch_ms);
        self.core.set_now(now);
    }

    pub fn on_foreground(&mut self) {
        self.screen.refresh_size();
        self.refresh_clock();
        self.draw();
    }

    pub fn on_key(&mut self, key: Key) -> Action {
        // Refresh before computing so "next" is relative to the current minute.
        if key == Key::Enter {
            self.refresh_clock();
        }
        self.core.on_key(key)
    }

    fn line(&self, y: isize, style: GlyphStyle, text: &str) -> isize {
        let w = self.screen.size().x;
        y + self.screen.text_in(Point::new(MARGIN, y), Point::new(w - MARGIN, y + 200), style, text) + 2
    }

    pub fn draw(&mut self) {
        self.screen.clear();
        match self.core.screen {
            View::Input => self.draw_input(),
            View::Result => self.draw_result(),
            View::StartTime => self.draw_start(),
            View::Samples => self.draw_samples(),
            View::Reference => self.draw_reference(),
        }
        self.screen.flush();
    }

    fn draw_input(&self) {
        let top = self.screen.header("Cron Explainer");
        self.screen.footer("⏎ explain · F1 samples · F2 syntax · F3 clear · F4 quit");
        let mut y = self.line(top + 4, GlyphStyle::Regular, "Cron expression:");
        let text = self.core.input.display_with_cursor('|');
        y = self.line(y + 8, GlyphStyle::Monospace, &text);
        if let Some(err) = &self.core.error {
            y = self.line(y + 8, GlyphStyle::Bold, err);
        } else if let Some(meaning) = self.core.live() {
            y = self.line(y + 8, GlyphStyle::Regular, &meaning);
        }
        y += 14;
        for row in FIELDS {
            y = self.line(y, GlyphStyle::Monospace, row);
        }
        y = self.line(y + 10, GlyphStyle::Small, "Try 30 9 * * mon-fri, or 0 0 13 * 5, or press F1.");
        self.line(y + 8, GlyphStyle::Small, "This app explains schedules. It doesn't run them.");
    }

    fn draw_result(&self) {
        let top = self.screen.header("Cron Explainer");
        let bottom = self.screen.footer("Backspace edit · F1 samples · F3 start time · F4 quit");
        let Some(labels) = self.core.labels() else { return };
        let mut y = self.line(top + 2, GlyphStyle::Monospace, self.core.input.as_str());
        if let Some(desc) = self.core.description() {
            y = self.line(y + 2, GlyphStyle::Regular, &desc);
        }
        y += 4;
        for (name, value) in labels {
            y = self.line(y, GlyphStyle::Small, &format!("{name}: {value}"));
        }
        y += 6;
        match self.core.start() {
            None => {
                self.line(y, GlyphStyle::Small, "Clock not set. Press F3 to type a start time.");
            }
            Some(start) => {
                let origin = if self.core.custom_start.is_some() { "from (typed)" } else { "from (clock)" };
                y = self.line(y, GlyphStyle::Bold, &format!("Next fires, {origin} {start}"));
                if self.core.never_fires() {
                    y = self.line(y, GlyphStyle::Regular, "Never fires: no matching date in the next 100 years.");
                }
                if let Some(first) = self.core.fires.first() {
                    y = self.line(y, GlyphStyle::Regular, &format!("First one {}.", first.wait_from(start)));
                }
                for t in &self.core.fires {
                    if y + 20 > bottom {
                        break;
                    }
                    y = self.line(y, GlyphStyle::Monospace, &t.with_weekday());
                }
            }
        }
    }

    fn draw_start(&self) {
        let top = self.screen.header("Start time");
        self.screen.footer("⏎ set · empty ⏎ use clock · F3 clear · F4 back");
        let mut y = self.line(top + 4, GlyphStyle::Regular, "Preview fires after (local):");
        y = self.line(y, GlyphStyle::Small, "YYYY-MM-DD HH:MM");
        y = self.line(y + 8, GlyphStyle::Monospace, &self.core.start_input.display_with_cursor('|'));
        if let Some(err) = &self.core.start_error {
            self.line(y + 8, GlyphStyle::Bold, err);
        }
    }

    fn draw_samples(&mut self) {
        let top = self.screen.header("Samples");
        let bottom = self.screen.footer("↑↓ move · ⏎ load · Backspace back");
        let labels: Vec<String> = SAMPLES.iter().map(|s| format!("{}  {}", s.label, s.expr)).collect();
        self.core.sample_rows = self.screen.list(top, bottom, &labels, &self.core.samples);
    }

    fn draw_reference(&mut self) {
        let top = self.screen.header("Syntax");
        let bottom = self.screen.footer("↑↓ scroll · Backspace back");
        let h = self.screen.line_height(GlyphStyle::Monospace);
        self.core.ref_rows = ((bottom - top) / h).max(1) as usize;
        self.core.ref_scroll = self.core.ref_scroll.min(self.core.max_ref_scroll());
        let mut y = top;
        for line in REFERENCE.iter().skip(self.core.ref_scroll).take(self.core.ref_rows) {
            self.screen.text_in(Point::new(MARGIN, y), Point::new(self.screen.size().x - MARGIN, y + h), GlyphStyle::Monospace, line);
            y += h;
        }
    }
}
