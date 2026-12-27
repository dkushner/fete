use std::{collections::BTreeMap, fmt, sync::Arc};

use jiff::civil::{Date, Time, Weekday};

use crate::{
    DefinitionError,
    period::{Dated, Period},
};

#[derive(Clone, Debug, Default)]
pub(crate) struct Definition {
    pub id: String,
    pub name: Option<String>,
    pub aliases: Vec<String>,
    pub time_zone: String,
    pub covers: Period,
    pub main_spans: Vec<String>,
    pub week: Vec<Dated<Vec<Weekday>>>,
    pub hours: BTreeMap<String, Vec<Dated<Vec<Hours>>>>,
    pub rules: Vec<Rule>,
    pub exceptions: Vec<Exception>,
}

/// A span of time within a day, used in [`Builder::hours`](crate::Builder::hours).
///
/// An end of midnight means the end of the day.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hours {
    pub(crate) kind: Arc<str>,
    pub(crate) opens: Opens,
    pub(crate) start: Time,
    pub(crate) end: Time,
}

impl Hours {
    /// Creates a span on the day it belongs to.
    ///
    /// `kind` is a label of your choice, such as `open` or `lessons`.
    /// [`Builder::main_spans`](crate::Builder::main_spans) uses it to pick the spans
    /// that count as open.
    pub fn new(kind: &str, start: Time, end: Time) -> Self {
        Self {
            kind: kind.into(),
            opens: Opens::SameDay,
            start,
            end,
        }
    }

    /// Starts the span on an earlier day. It then ends the next time the clock
    /// reads `end`, which may be after midnight.
    pub fn opens(mut self, opens: Opens) -> Self {
        self.opens = opens;
        self
    }
}

/// The day a span starts on, relative to the day it belongs to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum Opens {
    /// The day the span belongs to.
    #[default]
    SameDay,
    /// The day before, whether or not it is open.
    DayBefore,
    /// The last open day, skipping back over closed days.
    PreviousOpenDay,
    /// The previous day of the weekly pattern. The span is dropped if that day
    /// was closed.
    PreviousWeekDay,
}

/// A change that repeats, such as a holiday or a weekly late opening.
///
/// [`On`] picks the dates and [`Effect`] says what happens on them.
#[derive(Clone, Debug)]
pub struct Rule {
    pub(crate) id: String,
    pub(crate) name: Option<String>,
    pub(crate) on: On,
    pub(crate) observe: BTreeMap<i8, Move>,
    pub(crate) period: Period,
    pub(crate) weekdays: Option<Vec<Weekday>>,
    pub(crate) except_years: Vec<i16>,
    pub(crate) effect: Effect,
}

impl Rule {
    /// Creates a rule. The id must be unique within the calendar.
    pub fn new(id: impl Into<String>, on: On, effect: Effect) -> Self {
        Self {
            id: id.into(),
            name: None,
            on,
            observe: BTreeMap::new(),
            period: Period::default(),
            weekdays: None,
            except_years: Vec::new(),
            effect,
        }
    }

    /// Sets the name that [`Day::reason`](crate::Day::reason) returns. The id is
    /// used when there is none.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    /// Moves the rule when its date falls on `weekday`.
    ///
    /// ```
    /// use fete::{Effect, Move, On, Rule};
    /// use jiff::civil::Weekday::*;
    ///
    /// let new_year = Rule::new("new-year", On::yearly(1, 1), Effect::Closed)
    ///     .observe(Saturday, Move::NextOpen)
    ///     .observe(Sunday, Move::NextOpen);
    /// ```
    pub fn observe(mut self, weekday: Weekday, to: Move) -> Self {
        self.observe.insert(weekday.to_monday_zero_offset(), to);
        self
    }

    /// Limits the rule to dates in `range`, checked before any move.
    pub fn during(mut self, range: impl std::ops::RangeBounds<Date>) -> Self {
        self.period = Period::from_range(range);
        self
    }

    /// Limits the rule to these weekdays, checked before any move.
    pub fn only_on(mut self, weekdays: impl IntoIterator<Item = Weekday>) -> Self {
        self.weekdays = Some(weekdays.into_iter().collect());
        self
    }

    /// Skips the rule in these years, checked before any move.
    pub fn except_years(mut self, years: impl IntoIterator<Item = i16>) -> Self {
        self.except_years = years.into_iter().collect();
        self
    }
}

/// Where [`Rule::observe`] moves a rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// Moves by a number of days. Negative numbers move earlier.
    Days(i16),
    /// Moves to the first open day on or after the date.
    NextOpen,
    /// Moves to the last open day on or before the date.
    PreviousOpen,
}

/// The church calendar used to find Easter.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Easter {
    /// Easter in the Gregorian calendar.
    Western,
    /// Easter in the Julian calendar, given as a Gregorian date.
    Orthodox,
}

/// The dates a [`Rule`] applies to.
#[derive(Clone)]
#[non_exhaustive]
pub enum On {
    /// The same date every year.
    Yearly {
        /// The month, from 1 to 12.
        month: i8,
        /// The day of the month.
        day: i8,
    },
    /// A weekday counted within a month.
    NthWeekday {
        /// From 1 to 5, or from -1 to -5 to count from the end.
        nth: i8,
        /// The weekday to count.
        weekday: Weekday,
        /// The month, from 1 to 12.
        month: i8,
    },
    /// Every week on one weekday.
    Weekly(Weekday),
    /// Listed dates.
    Dates(Vec<Date>),
    /// A number of days from Easter Sunday.
    Easter {
        /// Which Easter to count from.
        kind: Easter,
        /// Days after Easter Sunday, or before it when negative.
        days: i16,
    },
    /// A number of days from another rule.
    Relative {
        /// The id of an earlier rule.
        rule: String,
        /// Days after that rule, or before it when negative.
        days: i16,
    },
    /// Dates worked out by a function that receives the year.
    Custom(Arc<dyn Fn(i16) -> Vec<Date> + Send + Sync>),
}

impl On {
    /// The same date every year.
    pub fn yearly(month: i8, day: i8) -> Self {
        Self::Yearly { month, day }
    }

    /// A weekday counted within a month. A negative `nth` counts from the end.
    ///
    /// ```
    /// use fete::On;
    /// use jiff::civil::Weekday::*;
    ///
    /// let first_monday_of_may = On::nth(1, Monday, 5);
    /// let last_monday_of_may = On::nth(-1, Monday, 5);
    /// ```
    pub fn nth(nth: i8, weekday: Weekday, month: i8) -> Self {
        Self::NthWeekday {
            nth,
            weekday,
            month,
        }
    }

    /// Every week on `weekday`.
    pub fn weekly(weekday: Weekday) -> Self {
        Self::Weekly(weekday)
    }

    /// For dates that follow no fixed pattern.
    pub fn dates(dates: impl IntoIterator<Item = Date>) -> Self {
        Self::Dates(dates.into_iter().collect())
    }

    /// Counts from Easter Sunday. Good Friday is `On::easter(Easter::Western, -2)`.
    pub fn easter(kind: Easter, days: i16) -> Self {
        Self::Easter { kind, days }
    }

    /// Counts from the observed date of a rule added earlier.
    pub fn relative(rule: impl Into<String>, days: i16) -> Self {
        Self::Relative {
            rule: rule.into(),
            days,
        }
    }

    /// For dates that need their own calculation. `dates` receives a year and
    /// returns that year's dates.
    ///
    /// ```
    /// use fete::On;
    /// use jiff::civil::date;
    ///
    /// let election_day = On::custom(|year| (year % 4 == 0).then(|| date(year, 11, 5)));
    /// ```
    pub fn custom<F, I>(dates: F) -> Self
    where
        F: Fn(i16) -> I + Send + Sync + 'static,
        I: IntoIterator<Item = Date>,
    {
        Self::Custom(Arc::new(move |year| dates(year).into_iter().collect()))
    }
}

impl fmt::Debug for On {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Yearly { month, day } => write!(f, "Yearly({month}, {day})"),
            Self::NthWeekday {
                nth,
                weekday,
                month,
            } => write!(f, "NthWeekday({nth}, {weekday:?}, {month})"),
            Self::Weekly(weekday) => write!(f, "Weekly({weekday:?})"),
            Self::Dates(dates) => write!(f, "Dates({dates:?})"),
            Self::Easter { kind, days } => write!(f, "Easter({kind:?}, {days})"),
            Self::Relative { rule, days } => write!(f, "Relative({rule:?}, {days})"),
            Self::Custom(_) => f.write_str("Custom"),
        }
    }
}

/// What a rule or exception does to a day.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Effect {
    /// Closes the day.
    Closed,
    /// Opens the day with the named hours, even if it was closed.
    Open(String),
    /// Uses the named hours if the day is open.
    Hours(String),
    /// Cuts a gap out of an open day.
    Interrupt {
        /// When the gap starts.
        start: Time,
        /// When the gap ends.
        end: Time,
    },
    /// Marks a date for relative rules to use.
    Nothing,
}

impl Effect {
    /// Opens the day with the named hours, even if it was closed.
    ///
    /// A rule cannot open a day that another rule closes, but an exception can.
    pub fn open(hours: impl Into<String>) -> Self {
        Self::Open(hours.into())
    }

    /// Uses the named hours if the day is open.
    pub fn hours(hours: impl Into<String>) -> Self {
        Self::Hours(hours.into())
    }

    /// Cuts the time from `start` to `end` out of an open day.
    pub fn interrupt(start: Time, end: Time) -> Self {
        Self::Interrupt { start, end }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Exception {
    pub dates: Vec<Date>,
    pub name: Option<String>,
    pub effect: Effect,
}

impl Definition {
    pub fn has_rule(&self, id: &str) -> bool {
        self.rules.iter().any(|rule| rule.id == id)
    }

    /// Fills in whatever this definition leaves out.
    pub fn inherit(
        mut self,
        parent: &Self,
        removed_rules: &[String],
    ) -> Result<Self, DefinitionError> {
        for id in removed_rules {
            if !parent.has_rule(id) {
                return Err(DefinitionError::new(format!(
                    "rule `{id}` cannot be removed because `{}` does not have it",
                    parent.id
                )));
            }
        }
        if self.time_zone.is_empty() {
            self.time_zone.clone_from(&parent.time_zone);
        }
        if self.covers == Period::default() {
            self.covers = parent.covers;
        }
        if self.main_spans.is_empty() {
            self.main_spans.clone_from(&parent.main_spans);
        }
        if self.week.is_empty() {
            self.week.clone_from(&parent.week);
        }
        for (name, periods) in &parent.hours {
            self.hours
                .entry(name.clone())
                .or_insert_with(|| periods.clone());
        }
        let kept = parent
            .rules
            .iter()
            .filter(|rule| !removed_rules.contains(&rule.id));
        self.rules = kept.cloned().chain(self.rules).collect();
        self.exceptions = [parent.exceptions.clone(), self.exceptions].concat();
        Ok(self)
    }
}
