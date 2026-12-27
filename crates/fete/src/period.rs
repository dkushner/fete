use std::ops::{Bound, RangeBounds};

use jiff::{ToSpan, civil::Date};

/// An inclusive range of dates that may be open at either end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Period {
    pub first: Option<Date>,
    pub last: Option<Date>,
}

impl Period {
    pub fn from_range(range: impl RangeBounds<Date>) -> Self {
        let first = match range.start_bound() {
            Bound::Included(&date) => Some(date),
            Bound::Excluded(&date) => Some(date.saturating_add(1.day())),
            Bound::Unbounded => None,
        };
        let last = match range.end_bound() {
            Bound::Included(&date) => Some(date),
            Bound::Excluded(&date) => Some(date.saturating_sub(1.day())),
            Bound::Unbounded => None,
        };
        Self { first, last }
    }

    pub fn contains(&self, date: Date) -> bool {
        self.first.is_none_or(|first| first <= date) && self.last.is_none_or(|last| date <= last)
    }

    pub fn is_empty(&self) -> bool {
        matches!((self.first, self.last), (Some(first), Some(last)) if first > last)
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Dated<T> {
    pub period: Period,
    pub value: T,
}

pub(crate) fn in_force<T>(entries: &[Dated<T>], date: Date) -> Option<&T> {
    entries
        .iter()
        .find(|entry| entry.period.contains(date))
        .map(|entry| &entry.value)
}
