//! Cron expression parser with human-readable descriptions.

extern crate alloc;
use alloc::string::String;
use alloc::vec::Vec;
use alloc::format;

/// A parsed cron field.
#[derive(Debug, Clone)]
pub enum CronField {
    Any,             // *
    Value(u8),       // 5
    Range(u8, u8),   // 1-5
    Step(u8),        // */15
}

/// Parsed 5-field cron expression.
pub struct CronExpr {
    pub minute: CronField,
    pub hour: CronField,
    pub dom: CronField,
    pub month: CronField,
    pub dow: CronField,
    pub raw: String,
}

#[derive(Debug)]
pub enum ParseError {
    WrongFieldCount,
    InvalidNumber,
    OutOfRange,
    InvalidRange,
    ZeroStep,
}

/// Parse a single cron field.
fn parse_field(s: &str, min: u8, max: u8) -> Result<CronField, ParseError> {
    if s == "*" {
        return Ok(CronField::Any);
    }
    // Step: */N
    if let Some(rest) = s.strip_prefix("*/") {
        let n: u8 = rest.parse().map_err(|_| ParseError::InvalidNumber)?;
        if n == 0 { return Err(ParseError::ZeroStep); }
        if n > max { return Err(ParseError::OutOfRange); }
        return Ok(CronField::Step(n));
    }
    // Range: A-B
    if let Some(dash) = s.find('-') {
        let a: u8 = s[..dash].parse().map_err(|_| ParseError::InvalidNumber)?;
        let b: u8 = s[dash + 1..].parse().map_err(|_| ParseError::InvalidNumber)?;
        if a < min || a > max || b < min || b > max { return Err(ParseError::OutOfRange); }
        if a > b { return Err(ParseError::InvalidRange); }
        return Ok(CronField::Range(a, b));
    }
    // Value
    let v: u8 = s.parse().map_err(|_| ParseError::InvalidNumber)?;
    if v < min || v > max { return Err(ParseError::OutOfRange); }
    Ok(CronField::Value(v))
}

/// Handle cron aliases like @hourly, @daily, etc.
fn resolve_alias(s: &str) -> Option<&str> {
    match s {
        "@yearly" | "@annually" => Some("0 0 1 1 *"),
        "@monthly" => Some("0 0 1 * *"),
        "@weekly" => Some("0 0 * * 0"),
        "@daily" | "@midnight" => Some("0 0 * * *"),
        "@hourly" => Some("0 * * * *"),
        _ => None,
    }
}

/// Parse a full 5-field cron expression.
pub fn parse(input: &str) -> Result<CronExpr, ParseError> {
    let s = input.trim();
    let resolved = resolve_alias(s).unwrap_or(s);

    let fields: Vec<&str> = resolved.split_whitespace().collect();
    if fields.len() != 5 { return Err(ParseError::WrongFieldCount); }

    Ok(CronExpr {
        minute: parse_field(fields[0], 0, 59)?,
        hour: parse_field(fields[1], 0, 23)?,
        dom: parse_field(fields[2], 1, 31)?,
        month: parse_field(fields[3], 1, 12)?,
        dow: parse_field(fields[4], 0, 6)?,
        raw: String::from(s),
    })
}

fn month_name(m: u8) -> &'static str {
    match m {
        1 => "Jan", 2 => "Feb", 3 => "Mar", 4 => "Apr", 5 => "May", 6 => "Jun",
        7 => "Jul", 8 => "Aug", 9 => "Sep", 10 => "Oct", 11 => "Nov", 12 => "Dec",
        _ => "???",
    }
}

fn dow_name(d: u8) -> &'static str {
    match d {
        0 => "Sun", 1 => "Mon", 2 => "Tue", 3 => "Wed", 4 => "Thu", 5 => "Fri", 6 => "Sat",
        _ => "???",
    }
}

impl CronExpr {
    /// Human-readable description.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        match &self.minute {
            CronField::Any => parts.push(String::from("every minute")),
            CronField::Value(v) => parts.push(format!("at minute {}", v)),
            CronField::Range(a, b) => parts.push(format!("minutes {}-{}", a, b)),
            CronField::Step(s) => parts.push(format!("every {} min", s)),
        }
        match &self.hour {
            CronField::Any => {}
            CronField::Value(v) => parts.push(format!("at {}:00", v)),
            CronField::Range(a, b) => parts.push(format!("hours {}-{}", a, b)),
            CronField::Step(s) => parts.push(format!("every {} hrs", s)),
        }
        match &self.dom {
            CronField::Any => {}
            CronField::Value(v) => parts.push(format!("on day {}", v)),
            CronField::Range(a, b) => parts.push(format!("days {}-{}", a, b)),
            CronField::Step(s) => parts.push(format!("every {} days", s)),
        }
        match &self.month {
            CronField::Any => {}
            CronField::Value(v) => parts.push(format!("in {}", month_name(*v))),
            CronField::Range(a, b) => parts.push(format!("{}-{}", month_name(*a), month_name(*b))),
            CronField::Step(s) => parts.push(format!("every {} months", s)),
        }
        match &self.dow {
            CronField::Any => {}
            CronField::Value(v) => parts.push(format!("on {}", dow_name(*v))),
            CronField::Range(a, b) => parts.push(format!("{}-{}", dow_name(*a), dow_name(*b))),
            CronField::Step(s) => parts.push(format!("every {} weekdays", s)),
        }
        let mut desc = String::new();
        for (i, p) in parts.iter().enumerate() {
            if i > 0 { desc.push_str(", "); }
            desc.push_str(p);
        }
        desc
    }

    /// Field breakdown for display.
    pub fn field_labels(&self) -> [(&'static str, String); 5] {
        [
            ("Minute", field_str(&self.minute)),
            ("Hour", field_str(&self.hour)),
            ("Day", field_str(&self.dom)),
            ("Month", field_str(&self.month)),
            ("Weekday", field_str(&self.dow)),
        ]
    }
}

fn field_str(f: &CronField) -> String {
    match f {
        CronField::Any => String::from("*"),
        CronField::Value(v) => format!("{}", v),
        CronField::Range(a, b) => format!("{}-{}", a, b),
        CronField::Step(s) => format!("*/{}", s),
    }
}

pub fn error_message(e: &ParseError) -> &'static str {
    match e {
        ParseError::WrongFieldCount => "Need 5 fields: min hr day mon wday",
        ParseError::InvalidNumber => "Invalid number in expression",
        ParseError::OutOfRange => "Value out of range",
        ParseError::InvalidRange => "Range start > end",
        ParseError::ZeroStep => "Step cannot be zero",
    }
}

/// Preset cron expression sample.
pub struct CronSample {
    pub label: &'static str,
    pub expr: &'static str,
}

pub static SAMPLES: &[CronSample] = &[
    CronSample { label: "Every minute", expr: "* * * * *" },
    CronSample { label: "Every hour", expr: "0 * * * *" },
    CronSample { label: "Daily at midnight", expr: "0 0 * * *" },
    CronSample { label: "Daily at 9am", expr: "0 9 * * *" },
    CronSample { label: "Every 15 minutes", expr: "*/15 * * * *" },
    CronSample { label: "Weekdays at 9am", expr: "0 9 * * 1-5" },
    CronSample { label: "Weekends at noon", expr: "0 12 * * 0,6" },
    CronSample { label: "1st of month", expr: "0 0 1 * *" },
    CronSample { label: "Every 6 hours", expr: "0 */6 * * *" },
    CronSample { label: "Jan 1 at midnight", expr: "0 0 1 1 *" },
];
