//! Calendars of open days and hours, built in Rust or loaded from YAML.
//!
//! Start with [`Calendar::builder`], then query it through [`ScheduleExt`].
//! The [README](https://github.com/dkushner/fete#readme) has worked examples.

mod builder;
mod calendar;
mod definition;
mod easter;
mod error;
mod period;
mod resolve;
mod schedule;
mod slots;
mod validate;
#[cfg(feature = "yaml")]
mod yaml;

pub use builder::Builder;
pub use calendar::Calendar;
pub use definition::{Easter, Effect, Hours, Move, On, Opens, Rule};
pub use error::{DefinitionError, LookupError};
pub use schedule::{Day, Days, Schedule, ScheduleExt, Span};
pub use slots::{Slot, Slots};

#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
