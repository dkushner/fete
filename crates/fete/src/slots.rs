use std::{collections::VecDeque, iter::FusedIterator};

use jiff::{SignedDuration, ZonedDateTime};

use crate::{Days, LookupError, Schedule};

/// A piece of open time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Slot {
    /// When the slot starts.
    pub start: ZonedDateTime,
    /// When the slot ends.
    pub end: ZonedDateTime,
}

/// Iterator over slots, returned by [`ScheduleExt::slots`](crate::ScheduleExt::slots).
#[derive(Debug)]
pub struct Slots<'a, S: ?Sized> {
    days: Days<'a, S>,
    length: SignedDuration,
    whole_only: bool,
    open: VecDeque<Slot>,
}

impl<'a, S: Schedule + ?Sized> Slots<'a, S> {
    pub(crate) fn new(days: Days<'a, S>, length: SignedDuration) -> Result<Self, LookupError> {
        if !length.is_positive() {
            return Err(LookupError::StepNotPositive);
        }
        Ok(Self {
            days,
            length,
            whole_only: false,
            open: VecDeque::new(),
        })
    }

    /// Drops the shorter slot left over when `length` does not fit evenly.
    pub fn whole_only(mut self) -> Self {
        self.whole_only = true;
        self
    }
}

impl<S: Schedule + ?Sized> Iterator for Slots<'_, S> {
    type Item = Slot;

    fn next(&mut self) -> Option<Slot> {
        loop {
            let Some(open) = self.open.front_mut() else {
                let day = self.days.next()?;
                self.open.extend(day.main_spans().map(|span| Slot {
                    start: span.start().clone(),
                    end: span.end().clone(),
                }));
                continue;
            };
            let start = open.start.clone();
            let whole = start
                .checked_add(self.length)
                .ok()
                .filter(|end| *end <= open.end);
            let is_whole = whole.is_some();
            let end = whole.unwrap_or_else(|| open.end.clone());
            if end == open.end {
                self.open.pop_front();
            } else {
                open.start = end.clone();
            }
            if is_whole || !self.whole_only {
                return Some(Slot { start, end });
            }
        }
    }
}

impl<S: Schedule + ?Sized> FusedIterator for Slots<'_, S> {}
