//! Cron expression parser.
//!
//! Syntax (Vixie/ISC cron, 5 fields): `minute hour day-of-month month day-of-week`.
//! Each field is a comma-separated list of items; an item is `*`, `N`, `A-B`,
//! `*/S`, `A-B/S` or `N/S` (`N/S` means `N-max/S`). Months and weekdays also
//! accept three-letter English names (`JAN`, `mon`, case-insensitive, usable in
//! ranges and lists). Day-of-week 7 is Sunday, like 0. The aliases `@yearly`,
//! `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight` and `@hourly` expand
//! to ordinary expressions. `@reboot` is recognised and rejected: it names an
//! event, not a time.
//!
//! Not supported (and rejected rather than guessed): `L`, `W`, `#`, `?`, a
//! seconds or year field, and wrapping ranges such as `22-2`.

use std::fmt;

/// One parsed field: the set of allowed values as a bitmask, plus whether the
/// text began with `*` (which changes how day-of-month and day-of-week combine).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// Bit `v` is set when value `v` matches. Day-of-week 7 is folded into bit 0.
    pub mask: u64,
    /// The field text started with `*` (so `*` and `*/2` count, `1-5` does not).
    pub star: bool,
    pub min: u8,
    pub max: u8,
}

impl Field {
    pub fn contains(&self, v: u8) -> bool { v < 64 && self.mask >> v & 1 == 1 }

    /// Allowed values, ascending.
    pub fn values(&self) -> Vec<u8> { (self.min..=self.max).filter(|&v| self.contains(v)).collect() }

    /// Smallest allowed value that is `>= from`.
    pub fn first_from(&self, from: u8) -> Option<u8> {
        if from > self.max {
            return None;
        }
        let shifted = self.mask >> from;
        (shifted != 0).then(|| from + shifted.trailing_zeros() as u8)
    }

    /// Every value in range matches.
    pub fn is_full(&self) -> bool { self.values().len() == (self.max - self.min + 1) as usize }
}

/// A parsed 5-field expression.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CronExpr {
    pub minute: Field,
    pub hour: Field,
    pub dom: Field,
    pub month: Field,
    pub dow: Field,
    /// The text as typed (trimmed).
    pub raw: String,
}

/// Which field an error is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Minute,
    Hour,
    DayOfMonth,
    Month,
    DayOfWeek,
}

impl Which {
    pub fn name(self) -> &'static str {
        match self {
            Which::Minute => "minute",
            Which::Hour => "hour",
            Which::DayOfMonth => "day of month",
            Which::Month => "month",
            Which::DayOfWeek => "day of week",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    Empty,
    WrongFieldCount(usize),
    /// `@reboot`: not a schedule.
    Reboot,
    UnknownAlias,
    /// An empty list item (`1,,2`, trailing comma) or empty range side.
    EmptyItem(Which),
    /// Not a number or a known name (including `+5`, `-1`, `1.5`).
    BadValue(Which),
    OutOfRange(Which),
    /// `A-B` with A greater than B.
    BackwardsRange(Which),
    /// `/0` or an unparsable step.
    BadStep(Which),
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ParseError::Empty => write!(f, "Type an expression"),
            ParseError::WrongFieldCount(n) if *n > 5 => {
                write!(f, "Need 5 fields (min hr day mon wday), got {n}. Leave off the command.")
            }
            ParseError::WrongFieldCount(n) => write!(f, "Need 5 fields (min hr day mon wday), got {n}"),
            ParseError::Reboot => write!(f, "@reboot has no time to compute"),
            ParseError::UnknownAlias => write!(f, "Unknown @alias"),
            ParseError::EmptyItem(w) => write!(f, "Empty item in {}", w.name()),
            ParseError::BadValue(w) => write!(f, "Bad value in {}", w.name()),
            ParseError::OutOfRange(w) => write!(f, "{} out of range", capitalize(w.name())),
            ParseError::BackwardsRange(w) => write!(f, "Range start > end in {}", w.name()),
            ParseError::BadStep(w) => write!(f, "Bad step in {}", w.name()),
        }
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(first) => first.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

const MONTH_NAMES: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];
const DOW_NAMES: [&str; 7] = ["sun", "mon", "tue", "wed", "thu", "fri", "sat"];

struct Spec {
    which: Which,
    min: u8,
    max: u8,
    /// Highest accepted number (7 for day-of-week).
    max_input: u8,
    names: &'static [&'static str],
    /// Number the first name maps to.
    name_base: u8,
}

const MINUTE: Spec = Spec { which: Which::Minute, min: 0, max: 59, max_input: 59, names: &[], name_base: 0 };
const HOUR: Spec = Spec { which: Which::Hour, min: 0, max: 23, max_input: 23, names: &[], name_base: 0 };
const DOM: Spec = Spec { which: Which::DayOfMonth, min: 1, max: 31, max_input: 31, names: &[], name_base: 0 };
const MONTH: Spec = Spec { which: Which::Month, min: 1, max: 12, max_input: 12, names: &MONTH_NAMES, name_base: 1 };
const DOW: Spec = Spec { which: Which::DayOfWeek, min: 0, max: 6, max_input: 7, names: &DOW_NAMES, name_base: 0 };

/// A number written with digits only (rejects `+5`, `-1`, ` 5`, empty).
fn digits(s: &str) -> Option<u32> {
    if s.is_empty() || s.len() > 4 || !s.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

fn value(s: &str, spec: &Spec) -> Result<u8, ParseError> {
    if s.is_empty() {
        return Err(ParseError::EmptyItem(spec.which));
    }
    if let Some(n) = digits(s) {
        if n < spec.min as u32 || n > spec.max_input as u32 {
            return Err(ParseError::OutOfRange(spec.which));
        }
        return Ok(n as u8);
    }
    if s.len() == 3 && !spec.names.is_empty() {
        let lower = s.to_ascii_lowercase();
        if let Some(i) = spec.names.iter().position(|n| *n == lower) {
            return Ok(spec.name_base + i as u8);
        }
    }
    Err(ParseError::BadValue(spec.which))
}

fn parse_field(text: &str, spec: &Spec) -> Result<Field, ParseError> {
    let mut mask: u64 = 0;
    for item in text.split(',') {
        if item.is_empty() {
            return Err(ParseError::EmptyItem(spec.which));
        }
        let (base, step) = match item.split_once('/') {
            Some((b, s)) => {
                let n = digits(s).ok_or(ParseError::BadStep(spec.which))?;
                if n == 0 || n > spec.max_input as u32 + 1 {
                    return Err(ParseError::BadStep(spec.which));
                }
                (b, Some(n as u8))
            }
            None => (item, None),
        };
        let (lo, hi) = if base == "*" {
            // Stops at `max` (6 for weekdays) so `*/2` is 0,2,4,6.
            (spec.min, spec.max)
        } else if let Some((a, b)) = base.split_once('-') {
            let (a, b) = (value(a, spec)?, value(b, spec)?);
            if a > b {
                return Err(ParseError::BackwardsRange(spec.which));
            }
            (a, b)
        } else {
            let v = value(base, spec)?;
            // `N/S` runs from N to the end of the range.
            (v, if step.is_some() { spec.max_input } else { v })
        };
        let step = step.unwrap_or(1);
        let mut v = lo;
        while v <= hi {
            let bit = if spec.which == Which::DayOfWeek && v == 7 { 0 } else { v };
            mask |= 1u64 << bit;
            match v.checked_add(step) {
                Some(n) => v = n,
                None => break,
            }
        }
    }
    Ok(Field { mask, star: text.starts_with('*'), min: spec.min, max: spec.max })
}

fn resolve_alias(s: &str) -> Result<&str, ParseError> {
    match s.to_ascii_lowercase().as_str() {
        "@yearly" | "@annually" => Ok("0 0 1 1 *"),
        "@monthly" => Ok("0 0 1 * *"),
        "@weekly" => Ok("0 0 * * 0"),
        "@daily" | "@midnight" => Ok("0 0 * * *"),
        "@hourly" => Ok("0 * * * *"),
        "@reboot" => Err(ParseError::Reboot),
        _ => Err(ParseError::UnknownAlias),
    }
}

/// Parse an expression or alias.
pub fn parse(input: &str) -> Result<CronExpr, ParseError> {
    let s = input.trim();
    if s.is_empty() {
        return Err(ParseError::Empty);
    }
    let expanded = if s.starts_with('@') { resolve_alias(s)? } else { s };
    let fields: Vec<&str> = expanded.split_whitespace().collect();
    if fields.len() != 5 {
        return Err(ParseError::WrongFieldCount(fields.len()));
    }
    Ok(CronExpr {
        minute: parse_field(fields[0], &MINUTE)?,
        hour: parse_field(fields[1], &HOUR)?,
        dom: parse_field(fields[2], &DOM)?,
        month: parse_field(fields[3], &MONTH)?,
        dow: parse_field(fields[4], &DOW)?,
        raw: s.to_string(),
    })
}
