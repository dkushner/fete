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
    /// Creates a span. A [`Calendar`](crate::Calendar) does this for you.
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

    /// The label given to [`Hours::new`](crate::Hours::new).
    pub fn kind(&self) -> &str {
        &self.kind
    }

    /// When the span starts.
    pub fn start(&self) -> &ZonedDateTime {
        &self.start
    }

    /// When the span ends. This moment is not part of the span.
    pub fn end(&self) -> &ZonedDateTime {
        &self.end
    }

    /// Whether the span counts as open.
    pub fn is_main(&self) -> bool {
        self.is_main
    }

    /// Whether `at` falls within the span.
    pub fn contains(&self, at: Timestamp) -> bool {
        self.start.timestamp() <= at && at < self.end.timestamp()
    }
}

/// The hours of one date, and the reason for them.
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

    /// The date these hours belong to.
    pub fn date(&self) -> Date {
        self.date
    }

    /// Every span of the day in order, including those that do not count as open.
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The spans that count as open, in order.
    pub fn main_spans(&self) -> impl DoubleEndedIterator<Item = &Span> {
        self.spans.iter().filter(|span| span.is_main)
    }

    /// Whether the day has any main spans.
    pub fn is_open(&self) -> bool {
        self.main_spans().next().is_some()
    }

    /// The name of the rule or exception that set this day's hours, if any.
    ///
    /// A rule without a name gives its id.
    pub fn reason(&self) -> Option<&str> {
        self.reason.as_deref()
    }
}

/// Something that knows the hours of each day.
///
/// [`Calendar`](crate::Calendar) implements this. Implement it for your own type to
/// get every method of [`ScheduleExt`].
pub trait Schedule {
    /// The time zone used to work out which date a moment falls on.
    fn time_zone(&self) -> &TimeZone;

    /// The first and last dates that `day` can answer.
    fn covers(&self) -> (Option<Date>, Option<Date>);

    /// Must succeed for every date within `covers`. Spans may start on an
    /// earlier date, but not before the previous open day began, and must end by
    /// midnight at the end of `date`.
    fn day(&self, date: Date) -> Result<Day, LookupError>;
}

/// Queries available on every [`Schedule`].
///
/// Only main spans count as open. See
/// [`Builder::main_spans`](crate::Builder::main_spans).
pub trait ScheduleExt: Schedule {
    /// Whether `date` has any open time.
    fn is_open_on(&self, date: Date) -> Result<bool, LookupError> {
        Ok(self.day(date)?.is_open())
    }

    /// Whether `at` falls within open time.
    ///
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

    /// The first open day after `after`, which is not itself included.
    fn next_open_day(&self, after: Date) -> Result<Date, LookupError> {
        find_open_day(self, after, 1)
    }

    /// The last open day before `before`, which is not itself included.
    fn previous_open_day(&self, before: Date) -> Result<Date, LookupError> {
        find_open_day(self, before, -1)
    }

    /// The next time a closed period ends.
    ///
    /// During open time this is the opening after the current one.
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
    ///
    /// During closed time this is the end of the next open period.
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

    /// The open days in `range`, which can be read from either end.
    ///
    /// A range without a start or end uses the calendar's coverage.
    ///
    /// ```
    /// use fete::{Calendar, Hours, ScheduleExt};
    /// use jiff::civil::{Weekday::*, date, time};
    ///
    /// let market = Calendar::builder("farmers-market", "America/Denver")
    ///     .week([Wednesday, Saturday])
    ///     .hours("default", [Hours::new("open", time(8, 0, 0, 0), time(12, 0, 0, 0))])
    ///     .build()?;
    ///
    /// let june = date(2026, 6, 1)..=date(2026, 6, 30);
    /// assert_eq!(market.open_days(june.clone())?.count(), 8);
    ///
    /// let last = market.open_days(june)?.next_back().unwrap();
    /// assert_eq!(last.date(), date(2026, 6, 27));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn open_days(&self, range: impl RangeBounds<Date>) -> Result<Days<'_, Self>, LookupError> {
        Days::new(self, range)
    }

    /// Cuts the main spans in `range` into slots of `length`.
    ///
    /// The last slot of a span can be shorter. [`Slots::whole_only`] drops it.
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

/// Iterator over open days, returned by [`ScheduleExt::open_days`].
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
