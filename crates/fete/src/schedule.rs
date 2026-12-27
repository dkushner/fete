use std::{iter::FusedIterator, ops::RangeBounds, sync::Arc};

use jiff::{SignedDuration, Timestamp, ToSpan, ZonedDateTime, civil::Date, tz::TimeZone};

use crate::{LookupError, Slots, period::Period};

const SEARCH_DAYS: usize = 3660;

// Time zone offsets can push the first and last supported dates out of range
const EDGE_DAYS: i32 = 3;

/// Open time on one day, from `start` up to but not including `end`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Span {
    kind: Arc<str>,
    start: ZonedDateTime,
    end: ZonedDateTime,
    is_main: bool,
}

impl Span {
    pub fn new(
        kind: impl Into<Arc<str>>,
        start: ZonedDateTime,
        end: ZonedDateTime,
        is_main: bool,
    ) -> Self {
        Self {
            kind: kind.into(),
            start,
            end,
            is_main,
        }
    }

    pub fn kind(&self) -> &str {
        &self.kind
    }

    pub fn start(&self) -> &ZonedDateTime {
        &self.start
    }

    pub fn end(&self) -> &ZonedDateTime {
        &self.end
    }

    pub fn is_main(&self) -> bool {
        self.is_main
    }

    pub fn contains(&self, at: Timestamp) -> bool {
        self.start.timestamp() <= at && at < self.end.timestamp()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Day {
    date: Date,
    spans: Vec<Span>,
    reason: Option<Arc<str>>,
}

impl Day {
    /// `spans` must be in order and must not overlap.
    pub fn new(date: Date, spans: Vec<Span>, reason: Option<Arc<str>>) -> Self {
        Self {
            date,
            spans,
            reason,
        }
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    pub fn main_spans(&self) -> impl DoubleEndedIterator<Item = &Span> {
        self.spans.iter().filter(|span| span.is_main)
    }

    pub fn is_open(&self) -> bool {
        self.main_spans().next().is_some()
    }

    /// The rule or exception that set this day's hours, if any.
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
}

pub trait Schedule {
    fn time_zone(&self) -> &TimeZone;

    /// The first and last dates that `day` can answer.
    fn covers(&self) -> (Option<Date>, Option<Date>);

    /// Must succeed for every date within `covers`. Spans may start on an
    /// earlier date, but not before the previous open day began, and must end by
    /// midnight at the end of `date`.
    fn day(&self, date: Date) -> Result<Day, LookupError>;
}

/// Queries available on every `Schedule`.
pub trait ScheduleExt: Schedule {
    fn is_open_on(&self, date: Date) -> Result<bool, LookupError> {
        Ok(self.day(date)?.is_open())
    }

    /// On the last covered day, time that belongs to a later day counts as closed.
    fn is_open_at(&self, at: Timestamp) -> Result<bool, LookupError> {
        let today = local_date(self, at);
        let is_open = |day: Day| day.main_spans().any(|span| span.contains(at));
        if is_open(self.day(today)?) {
            return Ok(true);
        }
        match self.next_open_day(today) {
            Ok(next) => Ok(is_open(self.day(next)?)),
            Err(_) => Ok(false),
        }
    }

    fn next_open_day(&self, after: Date) -> Result<Date, LookupError> {
        find_open_day(self, after, 1)
    }

    fn previous_open_day(&self, before: Date) -> Result<Date, LookupError> {
        find_open_day(self, before, -1)
    }

    /// The next time a closed period ends.
    fn next_open(&self, after: Timestamp) -> Result<ZonedDateTime, LookupError> {
        let today = local_date(self, after);
        let mut previous_end = today
            .yesterday()
            .ok()
            .and_then(|date| self.day(date).ok())
            .and_then(|day| Some(day.main_spans().next_back()?.end.timestamp()));
        for date in today.series(1.day()).take(SEARCH_DAYS) {
            for span in self.day(date)?.main_spans() {
                let start = span.start.timestamp();
                if start > after && previous_end != Some(start) {
                    return Ok(span.start.clone());
                }
                previous_end = Some(span.end.timestamp());
            }
        }
        Err(LookupError::NotFound)
    }

    /// The next time an open period ends.
    fn next_close(&self, after: Timestamp) -> Result<ZonedDateTime, LookupError> {
        let today = local_date(self, after);
        let mut close: Option<ZonedDateTime> = None;
        let mut last = today;
        for date in today.series(1.day()).take(SEARCH_DAYS) {
            let day = match self.day(date) {
                Ok(day) => day,
                Err(error) => {
                    return close.filter(|end| end.date() < date).ok_or(error);
                }
            };
            for span in day.main_spans() {
                if close.as_ref().is_some_and(|end| *end != span.start) {
                    return close.ok_or(LookupError::NotFound);
                }
                close = (span.end.timestamp() > after).then(|| span.end.clone());
            }
            last = date;
        }
        close
            .filter(|end| end.date() <= last)
            .ok_or(LookupError::NotFound)
    }

    fn open_days(&self, range: impl RangeBounds<Date>) -> Result<Days<'_, Self>, LookupError> {
        Days::new(self, range)
    }

    /// Cuts the main spans in `range` into slots of `length`.
    fn slots(
        &self,
        range: impl RangeBounds<Date>,
        length: SignedDuration,
    ) -> Result<Slots<'_, Self>, LookupError> {
        Slots::new(self.open_days(range)?, length)
    }
}

impl<S: Schedule + ?Sized> ScheduleExt for S {}

fn local_date<S: Schedule + ?Sized>(schedule: &S, at: Timestamp) -> Date {
    schedule.time_zone().to_datetime(at).date()
}

fn find_open_day<S: Schedule + ?Sized>(
    schedule: &S,
    from: Date,
    step: i32,
) -> Result<Date, LookupError> {
    for date in from.series(step.days()).skip(1).take(SEARCH_DAYS) {
        if schedule.day(date)?.is_open() {
            return Ok(date);
        }
    }
    Err(LookupError::NotFound)
}

#[derive(Debug)]
pub struct Days<'a, S: ?Sized> {
    schedule: &'a S,
    remaining: Option<(Date, Date)>,
}

impl<S: ?Sized> Clone for Days<'_, S> {
    fn clone(&self) -> Self {
        Self {
            schedule: self.schedule,
            remaining: self.remaining,
        }
    }
}

impl<'a, S: Schedule + ?Sized> Days<'a, S> {
    fn new(schedule: &'a S, range: impl RangeBounds<Date>) -> Result<Self, LookupError> {
        let (first, last) = schedule.covers();
        let covers = Period { first, last };
        let asked = Period::from_range(range);
        let start = asked
            .first
            .or(first)
            .unwrap_or(Date::MIN + EDGE_DAYS.days());
        let end = asked.last.or(last).unwrap_or(Date::MAX - EDGE_DAYS.days());
        if asked.is_empty() {
            return Ok(Self {
                schedule,
                remaining: None,
            });
        }
        for date in [start, end] {
            if !covers.contains(date) {
                return Err(LookupError::OutOfRange { date, first, last });
            }
        }
        Ok(Self {
            schedule,
            remaining: Some((start, end)),
        })
    }

    fn day(&self, date: Date) -> Option<Day> {
        let day = self
            .schedule
            .day(date)
            .expect("a schedule answers every date it covers");
        day.is_open().then_some(day)
    }
}

impl<S: Schedule + ?Sized> Iterator for Days<'_, S> {
    type Item = Day;

    fn next(&mut self) -> Option<Day> {
        while let Some((first, last)) = self.remaining {
            self.remaining = first
                .tomorrow()
                .ok()
                .filter(|next| *next <= last)
                .map(|next| (next, last));
            if let Some(day) = self.day(first) {
                return Some(day);
            }
        }
        None
    }
}

impl<S: Schedule + ?Sized> DoubleEndedIterator for Days<'_, S> {
    fn next_back(&mut self) -> Option<Day> {
        while let Some((first, last)) = self.remaining {
            self.remaining = last
                .yesterday()
                .ok()
                .filter(|previous| first <= *previous)
                .map(|previous| (first, previous));
            if let Some(day) = self.day(last) {
                return Some(day);
            }
        }
        None
    }
}

impl<S: Schedule + ?Sized> FusedIterator for Days<'_, S> {}
