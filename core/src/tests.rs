use crate::describe::{describe, shape, Shape};
use crate::expr::{parse, ParseError, Which};
use crate::next::DateTime;
use crate::samples::{REFERENCE, SAMPLES};
use crate::{Action, CronApp, CronExpr, Screen};
use precursor_appkit_core::date::Date;
use precursor_appkit_core::keys::Key;

fn dt(y: i32, mo: u8, d: u8, h: u8, mi: u8) -> DateTime { DateTime::ymd_hm(y, mo, d, h, mi).unwrap() }

fn fires(expr: &str, from: DateTime, n: usize) -> Vec<String> {
    parse(expr).unwrap().next_n(from, n).iter().map(|t| t.to_string()).collect()
}

fn next(expr: &str, from: DateTime) -> Option<String> {
    parse(expr).unwrap().next_after(from).map(|t| t.to_string())
}

// ---------- parsing ----------

#[test]
fn star_and_values() {
    let e = parse("5 4 3 2 1").unwrap();
    assert_eq!(e.minute.values(), vec![5]);
    assert_eq!(e.hour.values(), vec![4]);
    assert_eq!(e.dom.values(), vec![3]);
    assert_eq!(e.month.values(), vec![2]);
    assert_eq!(e.dow.values(), vec![1]);
    let all = parse("* * * * *").unwrap();
    assert!(all.minute.is_full() && all.hour.is_full() && all.dom.is_full());
    assert!(all.month.is_full() && all.dow.is_full());
    assert!(all.minute.star && all.dow.star);
    assert!(!e.minute.star);
}

#[test]
fn lists_ranges_steps() {
    let e = parse("0,15,30 1-3 */10 */3 1-5").unwrap();
    assert_eq!(e.minute.values(), vec![0, 15, 30]);
    assert_eq!(e.hour.values(), vec![1, 2, 3]);
    assert_eq!(e.dom.values(), vec![1, 11, 21, 31]);
    assert_eq!(e.month.values(), vec![1, 4, 7, 10]);
    assert_eq!(e.dow.values(), vec![1, 2, 3, 4, 5]);
}

#[test]
fn range_with_step_and_start_step() {
    // Audit: `1-5/2` and `0/15` were rejected.
    assert_eq!(parse("1-10/3 * * * *").unwrap().minute.values(), vec![1, 4, 7, 10]);
    assert_eq!(parse("0/15 * * * *").unwrap().minute.values(), vec![0, 15, 30, 45]);
    assert_eq!(parse("5/20 * * * *").unwrap().minute.values(), vec![5, 25, 45]);
    assert_eq!(parse("* 0-23/12 * * *").unwrap().hour.values(), vec![0, 12]);
}

#[test]
fn mixed_list_items() {
    let e = parse("0-5,30,45-55/5 * * * *").unwrap();
    assert_eq!(e.minute.values(), vec![0, 1, 2, 3, 4, 5, 30, 45, 50, 55]);
}

#[test]
fn weekday_seven_is_sunday() {
    // Audit: day-of-week 7 was rejected.
    let seven = parse("0 0 * * 7").unwrap();
    let zero = parse("0 0 * * 0").unwrap();
    assert_eq!(seven.dow.mask, zero.dow.mask);
    assert_eq!(seven.dow.values(), vec![0]);
    assert_eq!(parse("0 0 * * 5-7").unwrap().dow.values(), vec![0, 5, 6]);
    assert_eq!(parse("0 0 * * 0-7").unwrap().dow.values(), vec![0, 1, 2, 3, 4, 5, 6]);
    assert_eq!(parse("0 0 * * */2").unwrap().dow.values(), vec![0, 2, 4, 6]);
}

#[test]
fn names() {
    // Audit: names were rejected.
    assert_eq!(parse("0 0 * JAN mon").unwrap().month.values(), vec![1]);
    assert_eq!(parse("0 0 * jan-mar *").unwrap().month.values(), vec![1, 2, 3]);
    assert_eq!(parse("0 0 * * Mon-Fri").unwrap().dow.values(), vec![1, 2, 3, 4, 5]);
    assert_eq!(parse("0 0 * * sun,sat").unwrap().dow.values(), vec![0, 6]);
    assert_eq!(parse("0 0 * dec *").unwrap().month.values(), vec![12]);
    // Names are not valid in numeric-only fields.
    assert_eq!(parse("mon 0 * * *"), Err(ParseError::BadValue(Which::Minute)));
    assert_eq!(parse("0 0 * foo *"), Err(ParseError::BadValue(Which::Month)));
}

#[test]
fn aliases() {
    assert_eq!(parse("@hourly").unwrap().minute.values(), vec![0]);
    let d = parse("@daily").unwrap();
    assert_eq!((d.minute.values(), d.hour.values()), (vec![0], vec![0]));
    assert_eq!(parse("@midnight").unwrap().hour.values(), vec![0]);
    let w = parse("@weekly").unwrap();
    assert_eq!(w.dow.values(), vec![0]);
    let m = parse("@monthly").unwrap();
    assert_eq!(m.dom.values(), vec![1]);
    let y = parse("@yearly").unwrap();
    assert_eq!((y.dom.values(), y.month.values()), (vec![1], vec![1]));
    assert_eq!(parse("@annually").unwrap().month.values(), vec![1]);
    assert_eq!(parse("  @DAILY  ").unwrap().raw, "@DAILY");
    assert_eq!(parse("@reboot"), Err(ParseError::Reboot));
    assert_eq!(parse("@sometimes"), Err(ParseError::UnknownAlias));
}

#[test]
fn rejects_bad_input() {
    assert_eq!(parse(""), Err(ParseError::Empty));
    assert_eq!(parse("   "), Err(ParseError::Empty));
    assert_eq!(parse("* * * *"), Err(ParseError::WrongFieldCount(4)));
    assert_eq!(parse("* * * * * *"), Err(ParseError::WrongFieldCount(6)));
    assert_eq!(parse("60 * * * *"), Err(ParseError::OutOfRange(Which::Minute)));
    assert_eq!(parse("* 24 * * *"), Err(ParseError::OutOfRange(Which::Hour)));
    assert_eq!(parse("* * 0 * *"), Err(ParseError::OutOfRange(Which::DayOfMonth)));
    assert_eq!(parse("* * 32 * *"), Err(ParseError::OutOfRange(Which::DayOfMonth)));
    assert_eq!(parse("* * * 0 *"), Err(ParseError::OutOfRange(Which::Month)));
    assert_eq!(parse("* * * 13 *"), Err(ParseError::OutOfRange(Which::Month)));
    assert_eq!(parse("* * * * 8"), Err(ParseError::OutOfRange(Which::DayOfWeek)));
    assert_eq!(parse("5-1 * * * *"), Err(ParseError::BackwardsRange(Which::Minute)));
    assert_eq!(parse("*/0 * * * *"), Err(ParseError::BadStep(Which::Minute)));
    assert_eq!(parse("*/x * * * *"), Err(ParseError::BadStep(Which::Minute)));
    assert_eq!(parse("*/ * * * *"), Err(ParseError::BadStep(Which::Minute)));
    assert_eq!(parse("1,,2 * * * *"), Err(ParseError::EmptyItem(Which::Minute)));
    assert_eq!(parse("1, * * * *"), Err(ParseError::EmptyItem(Which::Minute)));
    assert_eq!(parse("-5 * * * *"), Err(ParseError::EmptyItem(Which::Minute)));
    assert_eq!(parse("1- * * * *"), Err(ParseError::EmptyItem(Which::Minute)));
}

#[test]
fn rejects_plus_signs_and_non_digits() {
    // Audit: `+5` parsed as 5 (u8::from_str accepts a leading plus).
    assert_eq!(parse("+5 * * * *"), Err(ParseError::BadValue(Which::Minute)));
    assert_eq!(parse("1.5 * * * *"), Err(ParseError::BadValue(Which::Minute)));
    assert_eq!(parse("0x5 * * * *"), Err(ParseError::BadValue(Which::Minute)));
    assert_eq!(parse("* * * * ?"), Err(ParseError::BadValue(Which::DayOfWeek)));
    assert_eq!(parse("* * L * *"), Err(ParseError::BadValue(Which::DayOfMonth)));
    assert_eq!(parse("99999 * * * *"), Err(ParseError::BadValue(Which::Minute)));
}

#[test]
fn error_messages_are_readable() {
    assert_eq!(parse("60 * * * *").unwrap_err().to_string(), "Minute out of range");
    assert_eq!(parse("* * * *").unwrap_err().to_string(), "Need 5 fields (min hr day mon wday), got 4");
    assert_eq!(parse("* * * * 8").unwrap_err().to_string(), "Day of week out of range");
}

#[test]
fn whitespace_is_flexible() {
    assert_eq!(parse("  0   12  *\t* 1 ").unwrap().raw, "0   12  *\t* 1");
    assert_eq!(parse("0   12  *\t* 1").unwrap().hour.values(), vec![12]);
}

#[test]
fn every_sample_parses() {
    // Audit: "Weekends at noon" shipped unparsable.
    for s in SAMPLES {
        assert!(parse(s.expr).is_ok(), "{} / {}", s.label, s.expr);
    }
    assert!(SAMPLES.len() > 10);
}

// ---------- next fire ----------

#[test]
fn every_minute_rolls_over() {
    assert_eq!(next("* * * * *", dt(2026, 11, 21, 10, 7)).unwrap(), "2026-11-21 10:08");
    assert_eq!(next("* * * * *", dt(2026, 12, 31, 23, 59)).unwrap(), "2027-01-01 00:00");
    assert_eq!(next("* * * * *", dt(2026, 11, 21, 9, 59)).unwrap(), "2026-11-21 10:00");
    assert_eq!(next("* * * * *", dt(2026, 2, 28, 23, 59)).unwrap(), "2026-03-01 00:00");
}

#[test]
fn strictly_after() {
    // A time that matches itself is not "next".
    assert_eq!(next("0 9 * * *", dt(2026, 11, 21, 9, 0)).unwrap(), "2026-11-22 09:00");
    assert_eq!(next("0 9 * * *", dt(2026, 11, 21, 8, 59)).unwrap(), "2026-11-21 09:00");
    assert!(parse("0 9 * * *").unwrap().fires_at(dt(2026, 11, 21, 9, 0)));
    assert!(!parse("0 9 * * *").unwrap().fires_at(dt(2026, 11, 21, 9, 1)));
}

#[test]
fn step_minutes() {
    assert_eq!(
        fires("*/15 * * * *", dt(2026, 11, 21, 10, 7), 5),
        ["2026-11-21 10:15", "2026-11-21 10:30", "2026-11-21 10:45", "2026-11-21 11:00", "2026-11-21 11:15"]
    );
}

#[test]
fn hour_and_minute_lists() {
    assert_eq!(
        fires("5,35 8,20 * * *", dt(2026, 11, 21, 8, 5), 4),
        ["2026-11-21 08:35", "2026-11-21 20:05", "2026-11-21 20:35", "2026-11-22 08:05"]
    );
    // Later minute in the same hour as the start, earlier minute the next hour.
    assert_eq!(next("10,50 * * * *", dt(2026, 11, 21, 3, 20)).unwrap(), "2026-11-21 03:50");
    assert_eq!(next("10,50 * * * *", dt(2026, 11, 21, 3, 50)).unwrap(), "2026-11-21 04:10");
}

#[test]
fn weekdays_skip_the_weekend() {
    // 2026-11-20 is a Friday; Nov 21-22 is the weekend.
    assert_eq!(Date::new(2026, 11, 20).unwrap().weekday(), 4);
    assert_eq!(
        fires("0 9 * * 1-5", dt(2026, 11, 20, 10, 0), 3),
        ["2026-11-23 09:00", "2026-11-24 09:00", "2026-11-25 09:00"]
    );
    assert_eq!(
        fires("0 12 * * 0,6", dt(2026, 11, 21, 12, 0), 3),
        ["2026-11-22 12:00", "2026-11-28 12:00", "2026-11-29 12:00"]
    );
    assert_eq!(next("0 0 * * mon", dt(2026, 11, 21, 0, 0)).unwrap(), "2026-11-23 00:00");
    // 7 and 0 are the same Sunday.
    assert_eq!(next("0 0 * * 7", dt(2026, 11, 21, 0, 0)), next("0 0 * * 0", dt(2026, 11, 21, 0, 0)));
    assert_eq!(next("0 0 * * 7", dt(2026, 11, 21, 0, 0)).unwrap(), "2026-11-22 00:00");
}

#[test]
fn cron_weekday_numbering() {
    assert_eq!(dt(2026, 11, 22, 0, 0).cron_weekday(), 0); // Sunday
    assert_eq!(dt(2026, 11, 23, 0, 0).cron_weekday(), 1); // Monday
    assert_eq!(dt(2026, 11, 21, 0, 0).cron_weekday(), 6); // Saturday
    assert_eq!(dt(1970, 1, 1, 0, 0).cron_weekday(), 4); // Thursday
}

#[test]
fn month_lengths() {
    // Day 31 skips 30-day months and February.
    assert_eq!(
        fires("30 2 31 * *", dt(2026, 4, 1, 0, 0), 4),
        ["2026-05-31 02:30", "2026-07-31 02:30", "2026-08-31 02:30", "2026-10-31 02:30"]
    );
    assert_eq!(next("0 0 30 * *", dt(2026, 1, 30, 0, 0)).unwrap(), "2026-03-30 00:00");
    assert_eq!(next("0 0 29 * *", dt(2027, 1, 29, 0, 0)).unwrap(), "2027-03-29 00:00");
    assert_eq!(next("0 0 28 2 *", dt(2026, 1, 1, 0, 0)).unwrap(), "2026-02-28 00:00");
}

#[test]
fn leap_years() {
    assert_eq!(next("0 0 29 2 *", dt(2026, 3, 1, 0, 0)).unwrap(), "2028-02-29 00:00");
    assert_eq!(next("0 0 29 2 *", dt(2028, 2, 29, 0, 0)).unwrap(), "2032-02-29 00:00");
    // 2100 is not a leap year (divisible by 100, not 400); 2000 was.
    assert_eq!(next("0 0 29 2 *", dt(2096, 3, 1, 0, 0)).unwrap(), "2104-02-29 00:00");
    assert_eq!(next("0 0 29 2 *", dt(1997, 1, 1, 0, 0)).unwrap(), "2000-02-29 00:00");
    // The day after Feb 28 in a leap year is Feb 29, otherwise Mar 1.
    assert_eq!(next("* * * * *", dt(2028, 2, 28, 23, 59)).unwrap(), "2028-02-29 00:00");
    assert_eq!(next("* * * * *", dt(2027, 2, 28, 23, 59)).unwrap(), "2027-03-01 00:00");
    assert_eq!(next("* * * * *", dt(2100, 2, 28, 23, 59)).unwrap(), "2100-03-01 00:00");
}

#[test]
fn dom_or_dow_when_both_restricted() {
    // 2026-11-06 is a Friday. `0 0 13 * 5` = the 13th OR any Friday.
    assert_eq!(Date::new(2026, 11, 6).unwrap().weekday(), 4);
    assert_eq!(
        fires("0 0 13 * 5", dt(2026, 11, 1, 0, 0), 8),
        [
            "2026-11-06 00:00",
            "2026-11-13 00:00",
            "2026-11-20 00:00",
            "2026-11-27 00:00",
            "2026-12-04 00:00",
            "2026-12-11 00:00",
            "2026-12-13 00:00", // a Sunday, matched by day-of-month alone
            "2026-12-18 00:00",
        ]
    );
}

#[test]
fn dom_and_dow_when_one_is_star() {
    // Only the 13th, regardless of weekday.
    assert_eq!(
        fires("0 0 13 * *", dt(2026, 11, 1, 0, 0), 3),
        ["2026-11-13 00:00", "2026-12-13 00:00", "2027-01-13 00:00"]
    );
    // Only Fridays.
    assert_eq!(fires("0 0 * * 5", dt(2026, 11, 1, 0, 0), 2), ["2026-11-06 00:00", "2026-11-13 00:00"]);
    // `*/2` starts with `*`, so Vixie cron ANDs it with the weekday:
    // odd days (1,3,5..) that are also Fridays.
    assert_eq!(fires("0 0 */2 * 5", dt(2026, 11, 1, 0, 0), 2), ["2026-11-13 00:00", "2026-11-27 00:00"]);
}

#[test]
fn or_rule_with_month() {
    // 1st OR Monday, in January only. Jan 1 2027 is a Friday.
    assert_eq!(
        fires("0 0 1 1 1", dt(2026, 12, 31, 0, 0), 4),
        ["2027-01-01 00:00", "2027-01-04 00:00", "2027-01-11 00:00", "2027-01-18 00:00"]
    );
}

#[test]
fn month_restriction_and_year_rollover() {
    assert_eq!(next("0 0 1 1 *", dt(2026, 11, 21, 0, 0)).unwrap(), "2027-01-01 00:00");
    assert_eq!(
        fires("0 0 1 1,4,7,10 *", dt(2026, 11, 21, 0, 0), 3),
        ["2027-01-01 00:00", "2027-04-01 00:00", "2027-07-01 00:00"]
    );
    assert_eq!(next("0 0 * jun *", dt(2026, 11, 21, 0, 0)).unwrap(), "2027-06-01 00:00");
    assert_eq!(next("@yearly", dt(2026, 1, 1, 0, 0)).unwrap(), "2027-01-01 00:00");
    assert_eq!(next("@monthly", dt(2026, 12, 15, 0, 0)).unwrap(), "2027-01-01 00:00");
    assert_eq!(next("@weekly", dt(2026, 11, 21, 0, 0)).unwrap(), "2026-11-22 00:00");
    assert_eq!(next("@hourly", dt(2026, 11, 21, 23, 30)).unwrap(), "2026-11-22 00:00");
}

#[test]
fn never_fires_returns_none() {
    assert_eq!(next("0 0 31 2 *", dt(2026, 1, 1, 0, 0)), None);
    assert_eq!(next("0 0 30 2 *", dt(2026, 1, 1, 0, 0)), None);
    assert_eq!(next("0 0 31 4,6,9,11 *", dt(2026, 1, 1, 0, 0)), None);
    let e = parse("0 0 31 2 *").unwrap();
    assert!(e.next_n(dt(2026, 1, 1, 0, 0), 5).is_empty());
}

#[test]
fn business_hours_window() {
    assert_eq!(
        fires("*/30 9-10 * * 1-5", dt(2026, 11, 20, 10, 30), 3),
        ["2026-11-23 09:00", "2026-11-23 09:30", "2026-11-23 10:00"]
    );
}

#[test]
fn end_of_supported_range_terminates() {
    assert_eq!(next("0 0 1 1 *", dt(9999, 12, 31, 23, 59)), None);
    assert_eq!(next("* * * * *", dt(9999, 12, 31, 23, 59)), None);
}

#[test]
fn fires_at_agrees_with_next() {
    let e = parse("*/20 6-8 * 3 mon-wed").unwrap();
    let mut t = dt(2026, 2, 28, 12, 0);
    for _ in 0..40 {
        let n = e.next_after(t).unwrap();
        assert!(e.fires_at(n), "{n}");
        assert!(n > t);
        t = n;
    }
}

#[test]
fn brute_force_matches_next_after() {
    // Walk minute by minute and compare with the skipping search.
    let exprs = ["7,37 */5 * * *", "0 0 */9 * 2", "15 4 5-9 2,3 *", "59 23 29,30,31 * *"];
    for ex in exprs {
        let e = parse(ex).unwrap();
        let start = dt(2027, 2, 20, 3, 33);
        let mut brute = Vec::new();
        let mut t = start;
        while brute.len() < 6 && t.date.year < 2028 {
            t = t.plus_minute();
            if e.fires_at(t) {
                brute.push(t);
            }
        }
        assert_eq!(e.next_n(start, brute.len()), brute, "{ex}");
    }
}

// ---------- DateTime ----------

#[test]
fn datetime_from_epoch_ms() {
    assert_eq!(DateTime::from_epoch_ms(0), dt(1970, 1, 1, 0, 0));
    // 2026-11-21 13:45:59.999 UTC
    let days = Date::new(2026, 11, 21).unwrap().to_days() as u64;
    let ms = days * 86_400_000 + (13 * 3600 + 45 * 60 + 59) * 1000 + 999;
    assert_eq!(DateTime::from_epoch_ms(ms), dt(2026, 11, 21, 13, 45));
}

#[test]
fn datetime_parse() {
    assert_eq!(DateTime::parse("2026-11-21 09:05"), Some(dt(2026, 11, 21, 9, 5)));
    assert_eq!(DateTime::parse("2026-11-21T09:05"), Some(dt(2026, 11, 21, 9, 5)));
    assert_eq!(DateTime::parse("  2026-1-2 9:5 "), Some(dt(2026, 1, 2, 9, 5)));
    assert_eq!(DateTime::parse("2026-02-29 00:00"), None);
    assert_eq!(DateTime::parse("2028-02-29 00:00"), Some(dt(2028, 2, 29, 0, 0)));
    assert_eq!(DateTime::parse("2026-11-21 24:00"), None);
    assert_eq!(DateTime::parse("2026-11-21 12:60"), None);
    assert_eq!(DateTime::parse("2026-11-21"), None);
    assert_eq!(DateTime::parse("2026-11-21 10"), None);
    assert_eq!(DateTime::parse("2026-11-21 10:00:00"), None);
    assert_eq!(DateTime::parse("2026-11-21-1 10:00"), None);
    assert_eq!(DateTime::parse("+2026-11-21 10:00"), None);
    assert_eq!(DateTime::parse(""), None);
}

#[test]
fn datetime_plus_minute() {
    assert_eq!(dt(2026, 12, 31, 23, 59).plus_minute(), dt(2027, 1, 1, 0, 0));
    assert_eq!(dt(2026, 11, 21, 9, 59).plus_minute(), dt(2026, 11, 21, 10, 0));
    assert_eq!(dt(2026, 11, 21, 9, 3).plus_minute(), dt(2026, 11, 21, 9, 4));
    assert_eq!(dt(2026, 11, 21, 9, 3).to_string(), "2026-11-21 09:03");
}

// ---------- descriptions ----------

fn d(expr: &str) -> String { describe(&parse(expr).unwrap()) }

#[test]
fn descriptions_combine_minute_and_hour() {
    // Audit: `30 9 * * *` read as "at minute 30, at 9:00".
    assert_eq!(d("30 9 * * *"), "At 09:30");
    assert_eq!(d("0 0 * * *"), "At 00:00");
    assert_eq!(d("* * * * *"), "Every minute");
    assert_eq!(d("0 * * * *"), "Every hour, on the hour");
    assert_eq!(d("5 * * * *"), "At minute 5 of every hour");
    assert_eq!(d("*/15 * * * *"), "Every 15 minutes");
    assert_eq!(d("*/15 9 * * *"), "Every 15 minutes from 09:00 to 09:59");
    assert_eq!(d("0 */6 * * *"), "At :00 every 6 hours");
    assert_eq!(d("0 8,20 * * *"), "At 08:00, 20:00");
    assert_eq!(d("0,30 9 * * *"), "At 09:00, 09:30");
    assert_eq!(d("* 9 * * *"), "Every minute from 09:00 to 09:59");
    assert_eq!(d("15 9-17 * * *"), "At :15 past each hour from 09:00 to 17:00");
}

#[test]
fn descriptions_for_days() {
    assert_eq!(d("0 9 * * 1-5"), "At 09:00, Mon-Fri");
    assert_eq!(d("0 12 * * 0,6"), "At 12:00, on Sun, Sat");
    assert_eq!(d("0 12 * * 7"), "At 12:00, on Sun");
    assert_eq!(d("0 0 1 * *"), "At 00:00, on day 1 of the month");
    assert_eq!(d("0 0 1 1 *"), "At 00:00, on day 1 of the month, in Jan");
    assert_eq!(d("0 0 * jan-mar *"), "At 00:00, in Jan-Mar");
    assert_eq!(d("0 0 1 1,4,7,10 *"), "At 00:00, on day 1 of the month, every 3 months from Jan");
    assert_eq!(d("0 0 */2 * *"), "At 00:00, every 2 days of the month (from day 1)");
}

#[test]
fn descriptions_say_or_for_both_day_fields() {
    // Audit: `0 0 13 * 5` was described as "on day 13, on Fri" (reads as AND).
    assert_eq!(d("0 0 13 * 5"), "At 00:00, on day 13 of the month OR on Fri");
    // With a star in one day field the fields are ANDed.
    assert_eq!(d("0 0 13 * *"), "At 00:00, on day 13 of the month");
    assert_eq!(d("0 0 */2 * 5"), "At 00:00, every 2 days of the month (from day 1), on Fri");
}

#[test]
fn shapes() {
    let e = parse("0-59/15 1-3 5,9 */4 mon,wed,fri").unwrap();
    assert_eq!(shape(&e.minute), Shape::Step { start: 0, step: 15 });
    assert_eq!(shape(&e.hour), Shape::Range(1, 3));
    assert_eq!(shape(&e.dom), Shape::List(vec![5, 9]));
    assert_eq!(shape(&e.month), Shape::Step { start: 1, step: 4 });
    assert_eq!(shape(&e.dow), Shape::Step { start: 1, step: 2 });
    assert_eq!(shape(&parse("* * * * *").unwrap().minute), Shape::Any);
    assert_eq!(shape(&parse("7 * * * *").unwrap().minute), Shape::One(7));
    // Two evenly spaced values are a list, not a "step".
    assert_eq!(shape(&parse("10,20 * * * *").unwrap().minute), Shape::List(vec![10, 20]));
}

#[test]
fn equivalent_forms_describe_alike() {
    assert_eq!(d("0,15,30,45 * * * *"), d("*/15 * * * *"));
    assert_eq!(d("0-59/15 * * * *"), d("*/15 * * * *"));
    assert_eq!(d("0 0 * * 0"), d("0 0 * * 7"));
}

#[test]
fn describe_every_sample() {
    for s in SAMPLES {
        let text = d(s.expr);
        assert!(!text.is_empty(), "{}", s.expr);
        assert!(!text.contains('?'), "{}: {text}", s.expr);
    }
}

#[test]
fn field_labels_text() {
    let e = parse("*/15 9-17 1,15 jan-mar mon-fri").unwrap();
    let l = crate::field_labels(&e);
    assert_eq!(l[0], ("Minute", "every 15".to_string()));
    assert_eq!(l[1], ("Hour", "9-17".to_string()));
    assert_eq!(l[2], ("Day", "1, 15".to_string()));
    assert_eq!(l[3], ("Month", "Jan-Mar".to_string()));
    assert_eq!(l[4], ("Weekday", "Mon-Fri".to_string()));
}

// ---------- screens ----------

#[test]
fn the_meaning_shows_while_typing() {
    let mut app = CronApp::new();
    assert_eq!(app.live(), None);
    type_str(&mut app, "0 9 * *");
    assert_eq!(app.live(), None, "four fields are not a schedule yet");
    type_str(&mut app, " 1");
    assert_eq!(app.live().as_deref(), Some("At 09:00, on Mon"));
}

fn type_str(app: &mut CronApp, s: &str) {
    for c in s.chars() {
        app.on_key(Key::Char(c));
    }
}

#[test]
fn typing_aliases_works() {
    // Audit: `s`/`r` opened other screens before they could be typed, so
    // `@hourly` and `@yearly` (both contain `r`) could not be entered.
    let mut app = CronApp::new();
    type_str(&mut app, "@hourly");
    assert_eq!(app.input.as_str(), "@hourly");
    assert_eq!(app.screen, Screen::Input);
    app.on_key(Key::Enter);
    assert_eq!(app.screen, Screen::Result);
    assert!(app.parsed.is_some());

    let mut app = CronApp::new();
    type_str(&mut app, "0 0 * * sun");
    app.on_key(Key::Enter);
    assert_eq!(app.screen, Screen::Result);
}

#[test]
fn error_stays_on_input_and_clears_on_edit() {
    let mut app = CronApp::new();
    type_str(&mut app, "61 * * * *");
    app.on_key(Key::Enter);
    assert_eq!(app.screen, Screen::Input);
    assert_eq!(app.error.as_deref(), Some("Minute out of range"));
    app.on_key(Key::Backspace);
    assert!(app.error.is_none());
}

#[test]
fn leaving_from_input() {
    let mut app = CronApp::new();
    assert_eq!(app.on_key(Key::Backspace), Action::Leave); // empty buffer
    type_str(&mut app, "ab");
    assert_eq!(app.on_key(Key::Backspace), Action::Stay); // deletes
    assert_eq!(app.input.as_str(), "a");
    assert_eq!(app.on_key(Key::F(4)), Action::Leave);
}

#[test]
fn every_screen_has_a_way_out() {
    for screen_key in [Key::F(1), Key::F(2)] {
        let mut app = CronApp::new();
        app.on_key(screen_key);
        assert_ne!(app.screen, Screen::Input);
        assert_eq!(app.on_key(Key::Backspace), Action::Stay);
        assert_eq!(app.screen, Screen::Input);
        app.on_key(screen_key);
        app.on_key(Key::F(4));
        assert_eq!(app.screen, Screen::Input);
    }
    let mut app = CronApp::new();
    type_str(&mut app, "* * * * *");
    app.on_key(Key::Enter);
    assert_eq!(app.on_key(Key::F(4)), Action::Leave);
    app.on_key(Key::F(3));
    assert_eq!(app.screen, Screen::StartTime);
    app.on_key(Key::F(4));
    assert_eq!(app.screen, Screen::Result);
}

#[test]
fn loading_every_sample_reaches_result() {
    let mut app = CronApp::new();
    for (i, sample) in SAMPLES.iter().enumerate() {
        app.on_key(Key::F(1));
        app.samples.selected = i;
        app.on_key(Key::Enter);
        assert_eq!(app.screen, Screen::Result, "{}", sample.expr);
        assert_eq!(app.input.as_str(), sample.expr);
        app.on_key(Key::Backspace);
    }
}

#[test]
fn sample_list_scrolls_and_clamps() {
    let mut app = CronApp::new();
    app.sample_rows = 5;
    app.on_key(Key::F(1));
    for _ in 0..100 {
        app.on_key(Key::Down);
    }
    assert_eq!(app.samples.selected, SAMPLES.len() - 1);
    for _ in 0..100 {
        app.on_key(Key::Up);
    }
    assert_eq!(app.samples.selected, 0);
}

#[test]
fn reference_scroll_clamps_to_content() {
    // Audit: the reference allowed scrolling past the end.
    let mut app = CronApp::new();
    app.ref_rows = 12;
    app.on_key(Key::F(2));
    for _ in 0..200 {
        app.on_key(Key::Down);
    }
    assert_eq!(app.ref_scroll, REFERENCE.len() - 12);
    for _ in 0..200 {
        app.on_key(Key::Up);
    }
    assert_eq!(app.ref_scroll, 0);
    app.ref_rows = 1000;
    assert_eq!(app.max_ref_scroll(), 0);
}

#[test]
fn reference_lines_are_short_enough() {
    assert!(REFERENCE.iter().all(|l| l.chars().count() <= 32));
}

#[test]
fn next_fires_use_the_clock() {
    let mut app = CronApp::new();
    app.set_now(Some(dt(2026, 11, 21, 10, 7)));
    type_str(&mut app, "*/15 * * * *");
    app.on_key(Key::Enter);
    assert_eq!(app.fires.len(), crate::app::FIRES_SHOWN);
    assert_eq!(app.fires[0], dt(2026, 11, 21, 10, 15));
    // The clock moves (app returns to foreground later): fires follow it.
    app.set_now(Some(dt(2026, 11, 21, 12, 1)));
    assert_eq!(app.fires[0], dt(2026, 11, 21, 12, 15));
}

#[test]
fn no_clock_means_no_fires_until_a_start_is_typed() {
    let mut app = CronApp::new();
    type_str(&mut app, "0 9 * * *");
    app.on_key(Key::Enter);
    assert!(app.start().is_none());
    assert!(app.fires.is_empty());
    assert!(!app.never_fires(), "no start time is not the same as never");
    app.on_key(Key::F(3));
    type_str(&mut app, "2026-11-21 10:00");
    app.on_key(Key::Enter);
    assert_eq!(app.screen, Screen::Result);
    assert_eq!(app.fires[0], dt(2026, 11, 22, 9, 0));
}

#[test]
fn bad_start_time_is_rejected() {
    let mut app = CronApp::new();
    type_str(&mut app, "0 9 * * *");
    app.on_key(Key::Enter);
    app.on_key(Key::F(3));
    type_str(&mut app, "2026-02-30 10:00");
    app.on_key(Key::Enter);
    assert_eq!(app.screen, Screen::StartTime);
    assert!(app.start_error.is_some());
    assert!(app.custom_start.is_none());
    // Letters are not typed into the start field.
    app.start_input.clear();
    app.on_key(Key::Char('x'));
    assert!(app.start_input.is_empty());
}

#[test]
fn empty_start_returns_to_the_clock() {
    let mut app = CronApp::new();
    app.set_now(Some(dt(2026, 11, 21, 10, 0)));
    type_str(&mut app, "0 * * * *");
    app.on_key(Key::Enter);
    app.on_key(Key::F(3));
    assert_eq!(app.start_input.as_str(), "2026-11-21 10:00");
    app.start_input.clear();
    app.on_key(Key::Char('2'));
    app.on_key(Key::Backspace);
    app.on_key(Key::Enter);
    assert!(app.custom_start.is_none());
    assert_eq!(app.fires[0], dt(2026, 11, 21, 11, 0));
}

#[test]
fn never_fires_is_flagged() {
    let mut app = CronApp::new();
    app.set_now(Some(dt(2026, 1, 1, 0, 0)));
    type_str(&mut app, "0 0 31 2 *");
    app.on_key(Key::Enter);
    assert!(app.never_fires());
}

#[test]
fn input_is_limited_and_ascii() {
    let mut app = CronApp::new();
    for _ in 0..200 {
        app.on_key(Key::Char('1'));
    }
    assert_eq!(app.input.len(), crate::app::MAX_INPUT);
    app.on_key(Key::F(3));
    assert!(app.input.is_empty());
    app.on_key(Key::Char('é'));
    assert!(app.input.is_empty());
}

#[test]
fn utf8_input_does_not_panic() {
    assert!(parse("é * * * *").is_err());
    assert!(parse("1-é * * * *").is_err());
    assert!(parse("*/é * * * *").is_err());
    assert!(parse("0 0 * * 日曜").is_err());
}

// ---- playtest, December 2026 ----

#[test]
fn steps_that_stop_early_say_so() {
    // These read "Every 10 minutes" and "every 2 hours from 08:00".
    assert_eq!(d("0-30/10 * * * *"), "Every 10 minutes from :00 to :30");
    assert_eq!(d("0 8-18/2 * * *"), "At 08:00, 10:00, 12:00, 14:00, 16:00, 18:00");
    assert_eq!(d("0 0 * 1-6/2 *"), "At 00:00, in Jan, Mar, May");
    assert_eq!(d("0 0 * * 1,3,5"), "At 00:00, on Mon, Wed, Fri");
    // 56 to 00 is four minutes, not seven.
    assert_eq!(d("*/7 * * * *"), "Every 7 minutes from :00 to :56");
    assert_eq!(d("0 */5 * * *"), "At 00:00, 05:00, 10:00, 15:00, 20:00");
}

#[test]
fn minute_and_hour_read_together() {
    assert_eq!(d("*/15 9-17 * * 1-5"), "Every 15 minutes from 09:00 to 17:59, Mon-Fri");
    assert_eq!(d("0,30 9-17 * * *"), "At :00, :30, 09:00 to 17:59");
    assert_eq!(d("5/15 * * * *"), "Every 15 minutes from :05");
    assert_eq!(d("0,45 * * * *"), "At :00, :45 of every hour");
}

/// No two different schedules may read the same.
#[test]
fn descriptions_are_unambiguous() {
    use std::collections::HashMap;
    let mut seen: HashMap<String, CronExpr> = HashMap::new();
    let mut check = |text: String| {
        let e = parse(&text).unwrap();
        if let Some(old) = seen.insert(describe(&e), e.clone()) {
            let same = (old.minute.mask, old.hour.mask, old.dom.mask) == (e.minute.mask, e.hour.mask, e.dom.mask);
            assert!(same, "{} and {} both read {}", old.raw, e.raw, describe(&e));
        }
    };
    for a in 0..60 {
        for s in 1..31 {
            for b in [a, (a + 3 * s).min(59), (a + 4 * s).min(59), 59] {
                check(format!("{a}-{b}/{s} 3 * * *"));
                check(format!("{a}-{b}/{s} * * * *"));
                if b < 24 && s < 24 {
                    check(format!("7 {a}-{b}/{s} * * *"));
                    check(format!("*/5 {a}-{b}/{s} * * *"));
                }
                if (1..32).contains(&a) && b < 32 {
                    check(format!("0 0 {a}-{b}/{s} * *"));
                }
            }
        }
    }
}

#[test]
fn fire_times_carry_their_weekday_and_wait() {
    let t = DateTime::parse("2027-01-16 20:41").unwrap();
    let next = parse("0 9 * * 1-5").unwrap().next_after(t).unwrap();
    assert_eq!(next.with_weekday(), "Mon 2027-01-18 09:00");
    assert_eq!(next.wait_from(t), "in 1 day 12 h");
    let soon = parse("45 * * * *").unwrap().next_after(t).unwrap();
    assert_eq!(soon.wait_from(t), "in 4 min");
    assert_eq!(parse("0 1 * * *").unwrap().next_after(t).unwrap().wait_from(t), "in 4 h 19 min");
}

#[test]
fn the_calendar_agrees_with_the_next_fires() {
    use precursor_appkit_core::date::YearMonth;
    for text in ["0 0 13 * 5", "30 9 * * mon-fri", "0 0 29 2 *", "*/7 3 */5 1-3 2", "0 0 31 * *", "0 0 31 2 *"] {
        let e = parse(text).unwrap();
        for (year, month) in [(2026, 2), (2026, 12), (2028, 2), (2100, 2), (2027, 3)] {
            let ym = YearMonth::new(year, month).unwrap();
            // Walk the fires of the month one by one.
            let mut want = 0u32;
            let mut t = DateTime { date: ym.first_day().add_days(-1), hour: 23, minute: 59 };
            while let Some(n) = e.next_after(t).filter(|n| ym.contains(n.date)) {
                want |= 1 << n.date.day;
                t = n;
            }
            assert_eq!(e.days_in(ym), want, "{text} {year}-{month}");
        }
    }
}

#[test]
fn the_calendar_turns_and_the_guide_follows_the_cursor() {
    let mut app = CronApp::new();
    app.set_now(DateTime::ymd_hm(2026, 12, 23, 9, 59));
    let at = |app: &CronApp| app.month().map(|m| (m.year, m.month));
    // Nothing typed: Enter explains an example.
    app.on_key(Key::Enter);
    assert_eq!((app.screen, app.input.as_str()), (Screen::Result, "30 9 * * mon-fri"));
    assert_eq!(at(&app), Some((2026, 12)));
    app.on_key(Key::Right);
    assert_eq!(at(&app), Some((2027, 1)));
    app.on_key(Key::Left);
    app.on_key(Key::Left);
    assert_eq!(at(&app), Some((2026, 11)));
    app.on_key(Key::Backspace);
    app.on_key(Key::F(3));
    // The calendar opens where the first fire is.
    let mut seen = Vec::new();
    for c in "0 0 29 2 *".chars() {
        seen.push(app.field_at_cursor());
        app.on_key(Key::Char(c));
    }
    assert_eq!(seen, [0, 0, 1, 1, 2, 2, 2, 3, 3, 4].map(Some));
    assert_eq!(app.live_next(), DateTime::ymd_hm(2028, 2, 29, 0, 0));
    app.on_key(Key::Enter);
    assert_eq!(at(&app), Some((2028, 2)));
    app.on_key(Key::Backspace);
    app.on_key(Key::Char(' '));
    assert_eq!(app.field_at_cursor(), None, "there is no sixth field");
}
