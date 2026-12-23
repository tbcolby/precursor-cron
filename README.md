# Cron Explainer

A cron expression explainer and next-fire previewer for the [Precursor](https://precursor.dev) handheld. Type an expression, see what it means in English, field by field, on the clock and on a calendar, and the next five times it would fire.

**It does not schedule or run anything.** There is no background job, no timer, no alarm and no notification: Xous gives apps no cron facility and this app does not build one. Use it to check a crontab line or to see what a schedule means. (Earlier versions were called "Cron Scheduler"; the name overstated it.)

Version 0.3. Not tested on a real device; it was run on Xous in an emulator.

## What it does

- Parses standard 5-field (Vixie/ISC) cron: `minute hour day-of-month month day-of-week`.
- Each field takes lists (`1,15,30`), ranges (`9-17`), steps (`*/15`, `10-40/10`, `5/15`), and mixes of those (`0-5,30,45-50/5`).
- Month and weekday names, any case: `jan`, `MON`, `mon-fri`. Weekday 7 is Sunday like 0.
- Aliases `@yearly`, `@annually`, `@monthly`, `@weekly`, `@daily`, `@midnight`, `@hourly`. `@reboot` is rejected because it has no time.
- English description that combines minute and hour (`30 9 * * *` is "At 09:30").
- Day-of-month and day-of-week follow cron's real rule: if both are restricted (neither starts with `*`) a day matches when **either** matches, and the description says "OR". If one starts with `*`, both must match. So `0 0 13 * 5` is the 13th or any Friday.
- **The day** as a strip of 24 hours with a line at every minute it fires, and **the month** as a calendar with a box around every day it fires on; Left and Right turn the pages.
- Next five fire times, computed with correct month lengths and leap years (2100 is not a leap year; a `29 2` schedule skips from 2096 to 2104). An expression that can never fire (`0 0 31 2 *`) says so after searching 100 years.
- The meaning and the next fire appear under the line as you type, and a guide marks the field the cursor is in.
- 17 built-in samples and a scrollable syntax card. Every sample is checked by a test.

## Where the time comes from

"Next fires" start from the device's local clock (`llio` local time), re-read when you press Enter and whenever the app comes to the front. If the clock has not been set, the app says so and you can type a start time with F3 (`YYYY-MM-DD HH:MM`); a typed start also works to ask "what would this do on 2028-02-28". Leave the field empty and press Enter to go back to the clock. There are no time zones and no daylight-saving handling: times are minutes on whatever clock you give it.

## Keys

| Screen | Keys |
|---|---|
| Expression | type; Left/Right move the cursor; Enter explain (on an empty field: an example); F1 samples; F2 syntax; F3 clear; Backspace delete (on an empty field: quit); F4 quit |
| Result | Left/Right turn the calendar; Backspace / Enter edit; F1 samples; F2 syntax; F3 start time; F4 quit |
| Start time | type digits, `-`, `:`; Enter set (empty: use clock); F3 clear; Backspace / F4 back |
| Samples | Up/Down; Enter load and explain; Backspace / F4 back |
| Syntax | Up/Down scroll; Backspace / F4 back |

The `∴` menu key belongs to the OS and is not used.

## Storage

None. Nothing is saved, so there is nothing to reload when PDDB bases change. The expression is forgotten when the app is restarted.

## Not supported

`L`, `W`, `#`, `?`, a seconds or year field, and wrapping ranges such as `22-2` are rejected with a message rather than guessed. Systemd timers and Quartz syntax are different languages. Fire times are minute-resolution.

## Layout

- `core/` (`cron-core`): parser (`expr.rs`), next-fire (`next.rs`), descriptions (`describe.rs`), samples and syntax text, screen state machine (`app.rs`). No Xous dependencies; 61 host tests including a brute-force minute walk that cross-checks the skipping search.
- `src/`: Xous shell on `precursor-appkit`.
- `manifest-fragment.json`: the `cron` entry for `apps/manifest.json`.
- `capture.py`: Renode capture sequence (unrun).

## Build

```bash
xous-dev-toolkit/bin/integrate --xous-root ~/xous-core --grade precursor-cron
cd precursor-cron/core && cargo test
```

## Author

Made by Tyler Colby, [Colby's Data Movers, LLC](https://colbysdatamovers.com). Licensed under the Apache License 2.0; see [LICENSE](LICENSE).
