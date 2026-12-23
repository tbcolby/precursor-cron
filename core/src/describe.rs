//! Plain-English description of an expression, built from the matched value
//! sets (so `0-59/15`, `*/15` and `0,15,30,45` read the same).

use crate::expr::{CronExpr, Field};

/// The shape of a field's value set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    Any,
    One(u8),
    Range(u8, u8),
    /// Evenly spaced values (three or more), `start`, `start+step`, … as far as
    /// the field goes.
    Step { start: u8, step: u8 },
    /// Evenly spaced, but stopping early: `0-30/10` is not `*/10`.
    StepTo { start: u8, end: u8, step: u8 },
    List(Vec<u8>),
}

pub fn shape(f: &Field) -> Shape {
    let v = f.values();
    if v.len() == (f.max - f.min + 1) as usize {
        return Shape::Any;
    }
    match v.len() {
        0 => return Shape::List(v),
        1 => return Shape::One(v[0]),
        _ => {}
    }
    let step = v[1] - v[0];
    if v.windows(2).all(|w| w[1] - w[0] == step) {
        if step == 1 {
            return Shape::Range(v[0], v[v.len() - 1]);
        }
        let end = v[v.len() - 1];
        if v.len() >= 3 && end + step > f.max {
            return Shape::Step { start: v[0], step };
        }
        if v.len() >= 4 {
            return Shape::StepTo { start: v[0], end, step };
        }
    }
    Shape::List(v)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];

fn month(v: u8) -> &'static str { MONTHS.get(v.wrapping_sub(1) as usize).copied().unwrap_or("?") }
pub(crate) fn day(v: u8) -> &'static str { DAYS.get(v as usize).copied().unwrap_or("?") }

fn join(items: &[String]) -> String { items.join(", ") }

fn list_with<F: Fn(u8) -> String>(v: &[u8], f: F) -> String {
    join(&v.iter().map(|&x| f(x)).collect::<Vec<_>>())
}

/// `:05, :20`
fn minutes_list(v: &[u8]) -> String { list_with(v, |m| format!(":{m:02}")) }

/// The minute field on its own.
fn minute_phrase(m: &Shape) -> String {
    match m {
        Shape::Any => "Every minute".into(),
        Shape::One(m) => format!("At :{m:02}"),
        Shape::Range(a, b) => format!("Every minute from :{a:02} to :{b:02}"),
        // Only a step that divides the hour keeps an even beat across hours.
        Shape::Step { start: 0, step } if 60 % step == 0 => format!("Every {step} minutes"),
        Shape::Step { start, step } if 60 % step == 0 && start < step => format!("Every {step} minutes from :{start:02}"),
        Shape::Step { start, step } => {
            let last = start + (59 - start) / step * step;
            format!("Every {step} minutes from :{start:02} to :{last:02}")
        }
        Shape::StepTo { start, end, step } => format!("Every {step} minutes from :{start:02} to :{end:02}"),
        Shape::List(v) => format!("At {}", minutes_list(v)),
    }
}

/// The hour field, following a minute phrase. Empty for every hour.
fn hour_phrase(e: &CronExpr) -> String {
    match shape(&e.hour) {
        Shape::Any => String::new(),
        Shape::One(h) => format!(", {h:02}:00 to {h:02}:59"),
        Shape::Range(a, b) => format!(", {a:02}:00 to {b:02}:59"),
        _ => format!(", in hours {}", list_with(&e.hour.values(), |h| h.to_string())),
    }
}

/// Describe the time of day (minute and hour fields together).
fn time_phrase(e: &CronExpr) -> String {
    let (m, h) = (shape(&e.minute), shape(&e.hour));
    match (&m, &h) {
        (Shape::One(m), Shape::One(h)) => format!("At {h:02}:{m:02}"),
        (Shape::One(0), Shape::Any) => "Every hour, on the hour".into(),
        (Shape::One(m), Shape::Any) => format!("At minute {m} of every hour"),
        (Shape::One(m), Shape::Step { start: 0, step }) if 24 % step == 0 => format!("At :{m:02} every {step} hours"),
        (Shape::One(m), Shape::Step { start, step }) if 24 % step == 0 && start < step => {
            format!("At :{m:02} every {step} hours from {start:02}:{m:02}")
        }
        (Shape::One(m), Shape::Range(a, b)) => format!("At :{m:02} past each hour from {a:02}:00 to {b:02}:00"),
        (Shape::One(m), _) => format!("At {}", list_with(&e.hour.values(), |h| format!("{h:02}:{m:02}"))),
        (Shape::List(ms), Shape::One(h)) => format!("At {}", list_with(ms, |m| format!("{h:02}:{m:02}"))),
        (Shape::List(_), Shape::Any) => format!("{} of every hour", minute_phrase(&m)),
        (Shape::Any | Shape::Step { start: 0, .. }, Shape::One(_) | Shape::Range(..)) => {
            // "Every 15 minutes from 09:00 to 17:59", unless "from" is taken.
            let (minute, hour) = (minute_phrase(&m), hour_phrase(e));
            if minute.contains("from") { minute + &hour } else { minute + " from" + hour.trim_start_matches(',') }
        }
        _ => minute_phrase(&m) + &hour_phrase(e),
    }
}

/// A field's set as short text: `*`, `5`, `1-5`, `*/15`, `1,3,5`.
pub fn field_text(f: &Field, name: &dyn Fn(u8) -> String) -> String {
    match shape(f) {
        Shape::Any => "any".into(),
        Shape::One(v) => name(v),
        Shape::Range(a, b) => format!("{}-{}", name(a), name(b)),
        Shape::Step { start, step } => {
            if start == f.min {
                format!("every {step}")
            } else {
                format!("every {step} from {}", name(start))
            }
        }
        Shape::StepTo { start, end, step } => format!("every {step} from {} to {}", name(start), name(end)),
        Shape::List(v) => join(&v.iter().map(|&x| name(x)).collect::<Vec<_>>()),
    }
}

fn dom_phrase(f: &Field) -> Option<String> {
    Some(match shape(f) {
        Shape::Any => return None,
        Shape::One(v) => format!("on day {v} of the month"),
        Shape::Range(a, b) => format!("on days {a}-{b} of the month"),
        Shape::Step { start, step } => {
            if start == 1 {
                format!("every {step} days of the month (from day 1)")
            } else {
                format!("every {step} days of the month from day {start}")
            }
        }
        Shape::StepTo { start, end, step } => format!("every {step} days from day {start} to day {end} of the month"),
        Shape::List(v) => format!("on days {} of the month", list_with(&v, |x| x.to_string())),
    })
}

fn dow_phrase(f: &Field) -> Option<String> {
    Some(match shape(f) {
        Shape::Any => return None,
        Shape::One(v) => format!("on {}", day(v)),
        Shape::Range(a, b) => format!("{}-{}", day(a), day(b)),
        _ => format!("on {}", list_with(&f.values(), |x| day(x).to_string())),
    })
}

fn month_phrase(f: &Field) -> Option<String> {
    Some(match shape(f) {
        Shape::Any => return None,
        Shape::One(v) => format!("in {}", month(v)),
        Shape::Range(a, b) => format!("in {}-{}", month(a), month(b)),
        Shape::Step { start, step } => format!("every {step} months from {}", month(start)),
        _ => format!("in {}", list_with(&f.values(), |x| month(x).to_string())),
    })
}

/// Do the two day fields combine with OR (both restricted)? See
/// [`CronExpr::day_matches`].
pub fn days_are_or(e: &CronExpr) -> bool { !e.dom.star && !e.dow.star }

/// One-sentence description, e.g. `At 09:30, Mon-Fri`.
pub fn describe(e: &CronExpr) -> String {
    let mut parts = vec![time_phrase(e)];
    match (dom_phrase(&e.dom), dow_phrase(&e.dow)) {
        (Some(d), Some(w)) => {
            if days_are_or(e) {
                parts.push(format!("{d} OR {w}"));
            } else {
                parts.push(format!("{d}, {w}"));
            }
        }
        (Some(d), None) => parts.push(d),
        (None, Some(w)) => parts.push(w),
        (None, None) => {}
    }
    if let Some(m) = month_phrase(&e.month) {
        parts.push(m);
    }
    join(&parts)
}

/// The five fields as `(label, text)` for the breakdown table.
pub fn field_labels(e: &CronExpr) -> [(&'static str, String); 5] {
    let num = |v: u8| v.to_string();
    [
        ("Minute", field_text(&e.minute, &num)),
        ("Hour", field_text(&e.hour, &num)),
        ("Day", field_text(&e.dom, &num)),
        ("Month", field_text(&e.month, &|v| month(v).to_string())),
        ("Weekday", field_text(&e.dow, &|v| day(v).to_string())),
    ]
}
