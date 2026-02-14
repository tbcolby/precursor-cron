# Cron Scheduler

A cron expression parser and explorer for the [Precursor](https://precursor.dev) handheld, with field breakdown, human-readable descriptions, samples, and syntax reference on the 336x536 monochrome 1-bit display.

## Features

- **Cron parser** — Parses 5-field cron expressions (min hr day mon wday)
- **Field breakdown** — Shows each field's parsed value
- **Human descriptions** — Converts expressions to readable English
- **Alias support** — @hourly, @daily, @weekly, @monthly, @yearly
- **10 sample expressions** — Common scheduling patterns to browse and load
- **Syntax reference** — Scrollable cheat sheet with ranges, steps, aliases

## Architecture

- `cron.rs` — 5-field parser, CronExpr, describe(), aliases, samples, error handling
- `app.rs` — 4-state machine (ExprInput → Parsed, Samples, Reference)
- `ui.rs` — Expression input, parsed breakdown, sample browser, reference card
- `main.rs` — Standard Xous event loop

## Controls

| Key | Action |
|-----|--------|
| Type | Enter cron expression |
| Enter | Parse expression |
| S | Browse samples |
| R | Syntax reference |
| Up/Down | Scroll |
| Left | Back |
| Menu (∴) | Quit |

---

## Development

This app was developed using the methodology described in [xous-dev-toolkit](https://github.com/tbcolby/xous-dev-toolkit) — an LLM-assisted approach to Precursor app development on macOS ARM64.

---

## Author

Made by Tyler Colby — [Colby's Data Movers, LLC](https://colbysdatamovers.com)

Contact: [tyler@colbysdatamovers.com](mailto:tyler@colbysdatamovers.com) | [GitHub Issues](https://github.com/tbcolby/precursor-cron/issues)

---

## License

Licensed under the Apache License, Version 2.0.

See [LICENSE](LICENSE) for the full text.
