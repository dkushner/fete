use std::{error::Error, fmt};

use jiff::civil::Date;

/// A calendar could not be built. The message says which part is wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DefinitionError {
    message: String,
}

impl DefinitionError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

impl fmt::Display for DefinitionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "invalid calendar: {}", self.message)
    }
}

impl Error for DefinitionError {}

/// A calendar could not answer a question.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LookupError {
    /// The answer needs a date outside the calendar's coverage.
    ///
    /// Searches return this too when they reach the end of the coverage.
    OutOfRange {
        /// The date that was needed.
        date: Date,
        /// The first covered date, if there is one.
        first: Option<Date>,
        /// The last covered date, if there is one.
        last: Option<Date>,
    },
    /// Nothing matched within ten years of the starting point.
    ///
    /// A calendar that never opens has no next opening, and one that never closes
    /// has no next closing.
    NotFound,
    /// The length given to [`ScheduleExt::slots`](crate::ScheduleExt::slots) was
    /// zero or negative.
    StepNotPositive,
}

impl fmt::Display for LookupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange { date, first, last } => {
                write!(f, "{date} is outside the calendar's coverage")?;
                match (first, last) {
                    (Some(first), Some(last)) => write!(f, " of {first} through {last}"),
                    (Some(first), None) => write!(f, ", which starts on {first}"),
                    (None, Some(last)) => write!(f, ", which ends on {last}"),
                    (None, None) => Ok(()),
                }
            }
            Self::NotFound => f.write_str("nothing found within ten years"),
            Self::StepNotPositive => f.write_str("slot length must be positive"),
        }
    }
}

impl Error for LookupError {}
