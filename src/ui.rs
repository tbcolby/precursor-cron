//! UI rendering for Cron Scheduler.

extern crate alloc;
use alloc::format;
use alloc::string::String;

use gam::{Gam, Point, Line, TextView, TextBounds, GlyphStyle};
use crate::app::{CronApp, AppState};
use crate::cron::SAMPLES;

const SCREEN_W: i16 = 336;
const HEADER_H: i16 = 30;
const FOOTER_Y: i16 = 490;

fn draw_header(gam: &Gam, title: &str) {
    gam.draw_rectangle(Point::new(0, 0), Point::new(SCREEN_W, HEADER_H)).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, 2), Point::new(SCREEN_W - 8, HEADER_H)));
    tv.style = GlyphStyle::Bold; tv.invert = true;
    tv.text = String::from(title);
    gam.post_textview(&mut tv).ok();
}

fn draw_footer(gam: &Gam, text: &str) {
    gam.draw_line(Line::new(Point::new(0, FOOTER_Y), Point::new(SCREEN_W, FOOTER_Y))).ok();
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(8, FOOTER_Y + 4), Point::new(SCREEN_W - 8, FOOTER_Y + 40)));
    tv.style = GlyphStyle::Small;
    tv.text = String::from(text);
    gam.post_textview(&mut tv).ok();
}

fn text_at(gam: &Gam, x: i16, y: i16, h: i16, s: &str, style: GlyphStyle) {
    let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(x, y), Point::new(SCREEN_W - 8, y + h)));
    tv.style = style; tv.text = String::from(s);
    gam.post_textview(&mut tv).ok();
}

pub fn draw(gam: &Gam, app: &CronApp) {
    gam.clear().ok();
    match app.state {
        AppState::ExprInput => draw_input(gam, app),
        AppState::Parsed => draw_parsed(gam, app),
        AppState::Samples => draw_samples(gam, app),
        AppState::Reference => draw_reference(gam, app),
    }
    gam.redraw().ok();
}

fn draw_input(gam: &Gam, app: &CronApp) {
    draw_header(gam, "Cron Scheduler");

    let mut y: i16 = 48;
    text_at(gam, 12, y, 22, "Enter cron expression:", GlyphStyle::Regular);
    y += 24;
    text_at(gam, 12, y, 18, "Format: min hr day mon wday", GlyphStyle::Small);
    y += 24;

    // Input field
    gam.draw_line(Line::new(Point::new(8, y + 24), Point::new(SCREEN_W - 8, y + 24))).ok();
    let display = if app.input.is_empty() { String::from("_") } else { let mut s = app.input.clone(); s.push('_'); s };
    text_at(gam, 12, y, 22, &display, GlyphStyle::Regular);
    y += 36;

    if let Some(err) = app.parse_error {
        text_at(gam, 12, y, 18, err, GlyphStyle::Small);
        y += 24;
    }

    y += 10;
    text_at(gam, 12, y, 18, "Field ranges:", GlyphStyle::Small);
    y += 18;
    text_at(gam, 16, y, 16, "Minute: 0-59  Hour: 0-23", GlyphStyle::Small);
    y += 16;
    text_at(gam, 16, y, 16, "Day: 1-31  Month: 1-12", GlyphStyle::Small);
    y += 16;
    text_at(gam, 16, y, 16, "Weekday: 0-6 (0=Sun)", GlyphStyle::Small);
    y += 24;
    text_at(gam, 12, y, 16, "Syntax: *  5  1-5  */15", GlyphStyle::Small);
    y += 16;
    text_at(gam, 12, y, 16, "Aliases: @hourly @daily @weekly", GlyphStyle::Small);

    draw_footer(gam, "Enter: parse  S)amples  R)eference  Menu: quit");
}

fn draw_parsed(gam: &Gam, app: &CronApp) {
    draw_header(gam, "Parsed Expression");

    if let Some(ref expr) = app.parsed {
        let mut y: i16 = 40;
        text_at(gam, 12, y, 22, &format!("Expr: {}", expr.raw), GlyphStyle::Regular);
        y += 28;

        gam.draw_line(Line::new(Point::new(8, y), Point::new(SCREEN_W - 8, y))).ok();
        y += 10;

        text_at(gam, 12, y, 22, "Field Breakdown:", GlyphStyle::Bold);
        y += 26;

        let fields = expr.field_labels();
        for (label, value) in &fields {
            text_at(gam, 16, y, 22, &format!("{:8} {}", label, value), GlyphStyle::Regular);
            y += 24;
        }
        y += 8;

        gam.draw_line(Line::new(Point::new(8, y), Point::new(SCREEN_W - 8, y))).ok();
        y += 10;

        text_at(gam, 12, y, 22, "Description:", GlyphStyle::Bold);
        y += 24;

        let desc = expr.describe();
        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(16, y), Point::new(SCREEN_W - 12, FOOTER_Y - 10)));
        tv.style = GlyphStyle::Regular;
        tv.text = desc;
        gam.post_textview(&mut tv).ok();
    }

    draw_footer(gam, "Left: edit  S)amples  Menu: back");
}

fn draw_samples(gam: &Gam, app: &CronApp) {
    draw_header(gam, "Sample Expressions");

    let start_y: i16 = 38;
    let line_h: i16 = 44;

    for (i, sample) in SAMPLES.iter().enumerate() {
        let y = start_y + (i as i16) * line_h;
        if y > FOOTER_Y - line_h { break; }
        let selected = i == app.sample_cursor;

        if selected {
            gam.draw_rectangle(Point::new(4, y - 2), Point::new(SCREEN_W - 4, y + line_h - 6)).ok();
        }

        let mut tv = TextView::new(TextBounds::BoundingBox(Point::new(12, y), Point::new(SCREEN_W - 12, y + 22)));
        tv.style = GlyphStyle::Regular;
        if selected { tv.invert = true; }
        tv.text = String::from(sample.label);
        gam.post_textview(&mut tv).ok();

        let mut tv2 = TextView::new(TextBounds::BoundingBox(Point::new(16, y + 22), Point::new(SCREEN_W - 12, y + line_h)));
        tv2.style = GlyphStyle::Small;
        if selected { tv2.invert = true; }
        tv2.text = String::from(sample.expr);
        gam.post_textview(&mut tv2).ok();
    }

    draw_footer(gam, "Up/Down: browse  Enter: load  Left: back");
}

fn draw_reference(gam: &Gam, app: &CronApp) {
    draw_header(gam, "Cron Reference");

    let lines: &[&str] = &[
        "CRON SYNTAX CHEAT SHEET",
        "",
        "Format: min hr day mon wday",
        "",
        "SPECIAL CHARACTERS:",
        "  *     every value",
        "  5     specific value",
        "  1-5   range (inclusive)",
        "  */15  every Nth step",
        "",
        "FIELD RANGES:",
        "  Minute   0-59",
        "  Hour     0-23",
        "  Day      1-31",
        "  Month    1-12",
        "  Weekday  0-6 (0=Sun)",
        "",
        "ALIASES:",
        "  @hourly   = 0 * * * *",
        "  @daily    = 0 0 * * *",
        "  @weekly   = 0 0 * * 0",
        "  @monthly  = 0 0 1 * *",
        "  @yearly   = 0 0 1 1 *",
        "",
        "EXAMPLES:",
        "  * * * * *      every minute",
        "  0 * * * *      every hour",
        "  0 9 * * 1-5    weekdays 9am",
        "  */15 * * * *   every 15 min",
        "  0 0 1 * *      1st of month",
    ];

    let visible = 26;
    let start_y: i16 = 36;
    let end = (app.ref_scroll + visible).min(lines.len());

    for i in app.ref_scroll..end {
        let row = i - app.ref_scroll;
        let y = start_y + (row as i16) * 17;
        text_at(gam, 8, y, 16, lines[i], GlyphStyle::Small);
    }

    draw_footer(gam, "Up/Down: scroll  Left: back");
}
