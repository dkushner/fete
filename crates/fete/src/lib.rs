#![doc = include_str!("../README.md")]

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
pub use definition::{Easter, Effect, Hours, Move, On, Rule};
pub use error::{DefinitionError, LookupError};
pub use schedule::{Day, Days, Schedule, ScheduleExt, Span};
pub use slots::{Slot, Slots};
