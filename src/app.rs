//! Drawing for Cron Explainer. Rules, parsing and next-fire maths are in
//! `cron-core`; this file reads the clock, maps nothing but draws.

use cron_core::samples::{REFERENCE, SAMPLES};
use cron_core::app::EXAMPLE;
use cron_core::{CronApp, CronExpr, DateTime, Screen as View};
use gam::menu::{PixelColor, Point};
use gam::GlyphStyle;
use precursor_appkit::date::{month_grid, month_name, Date, YearMonth};
use precursor_appkit::screen::Screen;

pub use cron_core::Action;
pub use precursor_appkit::keys::Key;

const MARGIN: isize = 8;

/// The five fields, for the guide under the input line.
const FIELDS: [(&str, &str); 5] =
    [("minute", "0-59"), ("hour", "0-23"), ("day", "1-31"), ("month", "1-12 or jan-dec"), ("weekday", "0-7 or sun-sat")];

/// Monday first.
const WEEK: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];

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
        // Three lines at most: the box is cleared first, footer and all if it reached it.
        let h = 3 * self.screen.line_height(style);
        y + self.screen.text_in(Point::new(MARGIN, y), Point::new(w - MARGIN, y + h), style, text) + 2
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
        let s = &self.screen;
        let top = s.header("Cron Explainer");
        s.footer("⏎ explain · F1 samples · F2 syntax · F3 clear · F4 quit");
        let right = s.size().x - MARGIN;
        let text = self.core.input.display_with_cursor('|');
        let long = text.chars().count() > 38;
        let h = s.line_height(GlyphStyle::Monospace) * if long { 2 } else { 1 };
        s.text_in(Point::new(MARGIN + 6, top + 9), Point::new(right - 2, top + 9 + h), GlyphStyle::Monospace, &text);
        s.frame(Point::new(MARGIN, top + 4), Point::new(right, top + 13 + h), 1);
        let mut y = top + 20 + h;
        if let Some(err) = &self.core.error {
            self.line(y, GlyphStyle::Bold, err);
        } else if let Some(meaning) = self.core.live() {
            let next = self.core.live_next().zip(self.core.start());
            let next = next.map(|(t, now)| format!("\nNext: {}, {}.", t.with_weekday(), t.wait_from(now))).unwrap_or_default();
            self.line(y, GlyphStyle::Regular, &(meaning + &next));
        } else if self.core.input.is_empty() {
            self.line(y, GlyphStyle::Regular, &format!("Five fields, or press Enter to try\n{EXAMPLE}"));
        }
        // The guide: five fields as columns, the one being typed in black.
        y += 74;
        let here = self.core.field_at_cursor();
        for (i, (name, range)) in FIELDS.iter().enumerate() {
            let row = y + i as isize * 24;
            s.text_in(Point::new(MARGIN + 28, row), Point::new(MARGIN + 110, row + 20), GlyphStyle::Bold, name);
            s.text_in(Point::new(MARGIN + 112, row), Point::new(right, row + 20), GlyphStyle::Regular, range);
            let (a, b) = (Point::new(MARGIN + 6, row + 2), Point::new(MARGIN + 18, row + 14));
            if here == Some(i) { s.fill(a, b, PixelColor::Dark) } else { s.frame(a, b, 1) }
        }
        y = self.line(y + 134, GlyphStyle::Small, "* is every value, */5 every fifth, 1-5 a range, 1,3 a list.");
        self.line(y + 4, GlyphStyle::Small, "This app explains schedules. It doesn't run them.");
    }

    fn draw_result(&self) {
        let s = &self.screen;
        let top = s.header("Cron Explainer");
        let bottom = s.footer("←→ month · F1 samples · F3 start · Backspace edit");
        let (Some(labels), Some(expr)) = (self.core.labels(), self.core.parsed.as_ref()) else { return };
        let mut y = self.line(top + 2, GlyphStyle::Monospace, self.core.input.as_str());
        if let Some(desc) = self.core.description() {
            y = self.line(y, GlyphStyle::Regular, &desc);
        }
        self.draw_day(y + 4, expr);
        y += 46;
        let small = s.line_height(GlyphStyle::Small);
        let half = s.size().x / 2 + 12;
        let Some(start) = self.core.start() else {
            y = self.line(y, GlyphStyle::Regular, "The clock isn't set. Press F3 to type a start time.");
            self.draw_labels(MARGIN, y + 6, &labels);
            return;
        };
        // The calendar on the left, the fields on the right.
        if let Some(month) = self.core.month() {
            self.draw_month(y, month, expr.days_in(month), start.date);
        }
        self.draw_labels(half, y + 18, &labels);
        y += 146;
        let origin = if self.core.custom_start.is_some() { "typed" } else { "clock" };
        s.text_in(Point::new(MARGIN, y), Point::new(s.size().x - MARGIN, y + small), GlyphStyle::Small, &format!("After {start} ({origin})"));
        y += small + 2;
        if self.core.never_fires() {
            self.line(y, GlyphStyle::Bold, "Never fires: no matching date in the next 100 years.");
        }
        for (i, t) in self.core.fires.iter().enumerate() {
            let h = s.line_height(GlyphStyle::Monospace);
            if y + h > bottom {
                break;
            }
            s.text_in(Point::new(MARGIN, y), Point::new(MARGIN + 190, y + h), GlyphStyle::Monospace, &t.with_weekday());
            let wait = t.wait_from(start);
            let style = if i == 0 { GlyphStyle::Bold } else { GlyphStyle::Small };
            s.text_in(Point::new(MARGIN + 196, y), Point::new(s.size().x - MARGIN, y + h), style, &wait);
            y += h + 1;
        }
    }

    fn draw_labels(&self, x: isize, top: isize, labels: &[(&'static str, String); 5]) {
        let right = self.screen.size().x - MARGIN;
        let mut y = top;
        for (name, value) in labels {
            y += self.screen.text_in(Point::new(x, y), Point::new(right, y + 28), GlyphStyle::Small, &format!("{name}: {value}")) + 2;
        }
    }

    /// The day as a strip of 24 hours: a line for every minute that fires.
    fn draw_day(&self, top: isize, expr: &CronExpr) {
        let s = &self.screen;
        // 13 pixels an hour: some minutes share a pixel, none is lost.
        let x = |minutes: isize| MARGIN + 4 + minutes * 13 / 60;
        let minutes = expr.minute.values();
        let mut bars: Vec<(isize, isize)> = Vec::new();
        for h in expr.hour.values() {
            for m in &minutes {
                let at = x(h as isize * 60 + *m as isize);
                match bars.last_mut() {
                    Some((_, end)) if at <= *end + 1 => *end = at,
                    _ => bars.push((at, at)),
                }
            }
        }
        // A single minute gets two pixels, to be seen.
        s.fill_rects(bars.iter().map(|&(a, b)| (Point::new(a, top), Point::new(b.max(a + (bars.len() < 60) as isize), top + 17))), PixelColor::Dark);
        s.line(Point::new(x(0), top + 20), Point::new(x(1440), top + 20));
        for h in (0..=24).step_by(6) {
            let at = x(h * 60);
            s.line(Point::new(at, top + 18), Point::new(at, top + 24));
            let left = (at - 5).min(s.size().x - MARGIN - 14);
            s.text_in(Point::new(left, top + 25), Point::new(left + 20, top + 39), GlyphStyle::Small, &h.to_string());
        }
    }

    /// A month with a box around the days it fires on, and a bar under today.
    fn draw_month(&self, top: isize, month: YearMonth, days: u32, today: Date) {
        const W: isize = 24;
        const H: isize = 18;
        let s = &self.screen;
        let small = s.line_height(GlyphStyle::Small);
        let cell = |col: usize, row: usize| Point::new(MARGIN + col as isize * W, top + 32 + row as isize * H);
        s.text_in(Point::new(MARGIN + 2, top), Point::new(MARGIN + 7 * W, top + 17), GlyphStyle::Bold, &format!("{} {}", month_name(month.month), month.year));
        for (i, d) in WEEK.iter().enumerate() {
            let p = Point::new(MARGIN + i as isize * W + 4, top + 17);
            s.text_in(p, Point::new(p.x + W - 5, p.y + small), GlyphStyle::Small, d);
        }
        let mut boxes = Vec::new();
        for (row, week) in month_grid(month).iter().enumerate() {
            for (col, day) in week.iter().enumerate() {
                let Some(day) = *day else { continue };
                let p = cell(col, row);
                let inset = if day < 10 { 8 } else { 5 };
                s.text_in(Point::new(p.x + inset, p.y + 2), Point::new(p.x + W + 4, p.y + 2 + small), GlyphStyle::Small, &day.to_string());
                if days >> day & 1 == 1 {
                    let (l, t, r, b) = (p.x + 1, p.y, p.x + W - 2, p.y + H - 2);
                    boxes.extend([(l, t, r, t), (l, b, r, b), (l, t, l, b), (r, t, r, b)]);
                }
                if month.contains(today) && today.day == day {
                    boxes.push((p.x + 4, p.y + H - 4, p.x + W - 5, p.y + H - 3));
                }
            }
        }
        s.fill_rects(boxes.iter().map(|&(l, t, r, b)| (Point::new(l, t), Point::new(r, b))), PixelColor::Dark);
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
