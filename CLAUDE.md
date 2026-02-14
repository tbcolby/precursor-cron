# Cron Scheduler — Build Notes
## What This Is
Cron expression parser and explorer for Precursor.
## Key Decisions
- 5-field standard cron (minute, hour, day, month, weekday)
- Supports *, value, range (1-5), step (*/15), and aliases (@daily etc.)
- Human-readable describe() builds English from parsed fields
- 10 preset samples for common scheduling patterns
- 4 states: ExprInput, Parsed, Samples, Reference
