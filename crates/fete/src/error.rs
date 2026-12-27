use std::{error::Error, fmt};

use jiff::civil::Date;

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

#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum LookupError {
    OutOfRange {
        date: Date,
        first: Option<Date>,
        last: Option<Date>,
    },
    /// Nothing matched within ten years of the starting point.
    NotFound,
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
