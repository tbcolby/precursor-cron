//! Cron Explainer core: a Vixie-style cron expression parser, English
//! descriptions, next-fire computation and the screen state machine. No Xous
//! dependencies; the app crate only draws and supplies the clock.
//!
//! This crate never schedules or runs anything. It answers "what does this
//! expression mean" and "when would it next fire".

pub mod app;
pub mod describe;
pub mod expr;
pub mod next;
pub mod samples;

pub use app::{Action, CronApp, Screen};
pub use describe::{describe, field_labels};
pub use expr::{parse, CronExpr, ParseError};
pub use next::DateTime;

#[cfg(test)]
mod tests;
