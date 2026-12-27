use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, PoisonError, RwLock},
};

use jiff::{
    ToSpan, ZonedDateTime,
    civil::{Date, DateTime, Time, date},
    tz::TimeZone,
};

use crate::{
    Builder, Day, DefinitionError, Effect, LookupError, Opens, Schedule, Span,
    definition::Definition,
    period::in_force,
    resolve::{Decision, MOVE_LIMIT, Year, resolve_year, week_is_open},
    validate::{may_overlap, validate},
};

/// Weekdays and leap years repeat after this long.
const OVERLAP_CHECK_YEARS: i32 = 28;

/// A calendar built in code or loaded from YAML. Clones share their data.
///
/// Query it with the methods of [`Schedule`] and
/// [`ScheduleExt`](crate::ScheduleExt).
#[derive(Clone)]
pub struct Calendar {
    inner: Arc<Inner>,
}

struct Inner {
    definition: Definition,
    time_zone: TimeZone,
    exceptions: HashMap<Date, Vec<usize>>,
    years: RwLock<HashMap<i16, Arc<Year>>>,
}

impl Calendar {
    /// Starts a calendar with an id of your choice and an IANA time zone name such
    /// as `Europe/Paris`.
    pub fn builder(id: impl Into<String>, time_zone: impl Into<String>) -> Builder {
        Builder::new(id.into(), time_zone.into())
    }

    #[cfg(feature = "yaml")]
    #[doc = include_str!("yaml.md")]
    pub fn from_yaml(yaml: &str) -> Result<Self, DefinitionError> {
        Self::from_yaml_with(yaml, |_| None)
    }

    /// Loads a calendar whose `extends` key names another one. `find` receives
    /// that name.
    ///
    /// See [`from_yaml`](Self::from_yaml) for the format.
    ///
    /// ```
    /// use fete::{Calendar, Hours, ScheduleExt};
    /// use jiff::civil::{Weekday::*, date, time};
    ///
    /// let library = Calendar::builder("library", "America/Chicago")
    ///     .week([Monday, Tuesday, Wednesday])
    ///     .hours("default", [Hours::new("open", time(10, 0, 0, 0), time(18, 0, 0, 0))])
    ///     .build()?;
    ///
    /// let yaml = "
    /// fete: 1
    /// extends: library
    /// id: library.hillside
    /// week:
    ///   - open: [sat]
    /// ";
    /// let hillside = Calendar::from_yaml_with(yaml, |id| {
    ///     (id == library.id()).then(|| library.clone())
    /// })?;
    /// assert!(hillside.is_open_on(date(2026, 6, 6))?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[cfg(feature = "yaml")]
    pub fn from_yaml_with(
        yaml: &str,
        find: impl FnOnce(&str) -> Option<Self>,
    ) -> Result<Self, DefinitionError> {
        let find = |id: &str| find(id).map(|parent| parent.inner.definition.clone());
        Self::from_definition(crate::yaml::parse(yaml, find)?)
    }

    /// Starts a calendar that keeps whatever it does not set itself. New rules
    /// and exceptions are added after the ones from this calendar.
    ///
    /// ```
    /// use fete::{Calendar, Effect, Hours, On, Rule, ScheduleExt};
    /// use jiff::civil::{Weekday::*, date, time};
    ///
    /// let office = Calendar::builder("office", "Africa/Nairobi")
    ///     .week([Monday, Tuesday, Wednesday, Thursday, Friday])
    ///     .hours("default", [Hours::new("open", time(8, 0, 0, 0), time(17, 0, 0, 0))])
    ///     .rule(Rule::new("new-year", On::yearly(1, 1), Effect::Closed))
    ///     .rule(Rule::new("founders-day", On::yearly(3, 10), Effect::Closed))
    ///     .build()?;
    ///
    /// let help_desk = office.extend("help-desk").remove_rule("founders-day").build()?;
    /// assert!(help_desk.is_open_on(date(2026, 3, 10))?);
    /// assert!(!help_desk.is_open_on(date(2026, 1, 1))?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn extend(&self, id: impl Into<String>) -> Builder {
        Builder::extending(id.into(), self.inner.definition.clone())
    }

    pub(crate) fn from_definition(definition: Definition) -> Result<Self, DefinitionError> {
        validate(&definition)?;
        let time_zone = TimeZone::get(&definition.time_zone)
            .map_err(|error| DefinitionError::new(error.to_string()))?;
        let mut exceptions: HashMap<Date, Vec<usize>> = HashMap::new();
        for (index, exception) in definition.exceptions.iter().enumerate() {
            for &date in &exception.dates {
                exceptions.entry(date).or_default().push(index);
            }
        }
        let inner = Inner {
            definition,
            time_zone,
            exceptions,
            years: RwLock::default(),
        };
        inner.check_overlaps()?;
        Ok(Self {
            inner: Arc::new(inner),
        })
    }

    /// The id given when the calendar was defined.
    pub fn id(&self) -> &str {
        &self.inner.definition.id
    }

    /// The display name, or the id if there is none.
    pub fn name(&self) -> &str {
        let definition = &self.inner.definition;
        definition.name.as_ref().unwrap_or(&definition.id)
    }

    /// Other names for the calendar.
    pub fn aliases(&self) -> &[String] {
        &self.inner.definition.aliases
    }
}

impl fmt::Debug for Calendar {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Calendar")
            .field("id", &self.id())
            .finish_non_exhaustive()
    }
}

impl Schedule for Calendar {
    fn time_zone(&self) -> &TimeZone {
        &self.inner.time_zone
    }

    fn covers(&self) -> (Option<Date>, Option<Date>) {
        let covers = self.inner.definition.covers;
        (covers.first, covers.last)
    }

    fn day(&self, date: Date) -> Result<Day, LookupError> {
        let covers = self.inner.definition.covers;
        if !covers.contains(date) {
            return Err(self.inner.out_of_range(date));
        }
        self.inner.day(date)
    }
}

/// The hours chosen for a day so far, and why.
struct Outcome<'a> {
    hours: Option<&'a str>,
    interruptions: Vec<(Time, Time)>,
    reason: Option<&'a str>,
}

impl Inner {
    fn year(&self, year: i16) -> Arc<Year> {
        let cached = self
            .years
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&year)
            .cloned();
        cached.unwrap_or_else(|| {
            let resolved = Arc::new(resolve_year(&self.definition, year));
            self.years
                .write()
                .unwrap_or_else(PoisonError::into_inner)
                .entry(year)
                .or_insert(resolved)
                .clone()
        })
    }

    fn day(&self, date: Date) -> Result<Day, LookupError> {
        let outcome = self.outcome(date);
        let spans = match outcome.hours {
            Some(hours) => self.spans(date, hours, &outcome.interruptions)?,
            None => Vec::new(),
        };
        Ok(Day::new(date, spans, outcome.reason.map(Into::into)))
    }

    fn check_overlaps(&self) -> Result<(), DefinitionError> {
        if !may_overlap(&self.definition) {
            return Ok(());
        }
        let covers = self.definition.covers;
        let first = covers.first.unwrap_or(date(2000, 1, 1));
        let last = first
            .saturating_add(OVERLAP_CHECK_YEARS.years())
            .min(covers.last.unwrap_or(Date::MAX));
        let mut previous: Option<Day> = None;
        for date in first.series(1.day()).take_while(|date| *date <= last) {
            let Ok(day) = self.day(date) else { break };
            let Some(opens) = day.spans().first().map(Span::start) else {
                continue;
            };
            let closes = previous.as_ref().and_then(|day| day.spans().last());
            if closes.is_some_and(|span| span.end() > opens) {
                return Err(DefinitionError::new(format!(
                    "hours for {date} overlap the open day before it"
                )));
            }
            previous = Some(day);
        }
        Ok(())
    }

    fn outcome(&self, date: Date) -> Outcome<'_> {
        let mut outcome = Outcome {
            hours: week_is_open(&self.definition, date).then_some("default"),
            interruptions: Vec::new(),
            reason: None,
        };
        if let Some(decision) = self.year(date.year()).get(&date) {
            self.apply_rules(decision, &mut outcome);
        }
        self.apply_exceptions(date, &mut outcome);
        outcome
    }

    fn opening_date(&self, date: Date, opens: Opens) -> Option<Date> {
        let is_open = |date: &Date| self.outcome(*date).hours.is_some();
        let mut earlier = date.series(-1.day()).skip(1).take(MOVE_LIMIT);
        match opens {
            Opens::SameDay => Some(date),
            Opens::DayBefore => earlier.next(),
            Opens::PreviousOpenDay => earlier.find(is_open),
            Opens::PreviousWeekDay => earlier
                .find(|date| week_is_open(&self.definition, *date))
                .filter(is_open),
        }
    }

    fn apply_rules<'a>(&'a self, decision: &Decision, outcome: &mut Outcome<'a>) {
        let changes = if decision.closed.is_some() {
            [decision.closed, None, None]
        } else {
            [decision.open, decision.hours, None]
        };
        let interruptions = decision.interruptions.iter().copied();
        for index in changes.into_iter().flatten().chain(interruptions) {
            let rule = &self.definition.rules[index];
            let label = rule.name.as_ref().unwrap_or(&rule.id);
            outcome.apply(&rule.effect, Some(label));
        }
    }

    fn apply_exceptions<'a>(&'a self, date: Date, outcome: &mut Outcome<'a>) {
        let indexes = self.exceptions.get(&date).map_or(&[][..], Vec::as_slice);
        for &index in indexes {
            let exception = &self.definition.exceptions[index];
            outcome.apply(&exception.effect, exception.name.as_deref());
        }
    }

    fn spans(
        &self,
        date: Date,
        hours: &str,
        interruptions: &[(Time, Time)],
    ) -> Result<Vec<Span>, LookupError> {
        let hours = in_force(&self.definition.hours[hours], date).map_or(&[][..], Vec::as_slice);
        let gaps: Vec<_> = interruptions
            .iter()
            .map(|&(start, end)| clock_span(date, start, end))
            .collect::<Option<_>>()
            .ok_or_else(|| self.out_of_range(date))?;
        let main = &self.definition.main_spans;
        let mut spans = Vec::with_capacity(hours.len());
        for hours in hours {
            let Some(opening_date) = self.opening_date(date, hours.opens) else {
                continue;
            };
            let is_main = main.is_empty() || main.iter().any(|kind| **kind == *hours.kind);
            let open = clock_span(opening_date, hours.start, hours.end)
                .ok_or_else(|| self.out_of_range(date))?;
            for (start, end) in gaps.iter().fold(vec![open], without) {
                let start = self.instant(date, start)?;
                let end = self.instant(date, end)?;
                if start < end {
                    spans.push(Span::new(hours.kind.clone(), start, end, is_main));
                }
            }
        }
        Ok(spans)
    }

    fn instant(&self, date: Date, at: DateTime) -> Result<ZonedDateTime, LookupError> {
        at.to_zoned_datetime(self.time_zone.clone())
            .map_err(|_| self.out_of_range(date))
    }

    fn out_of_range(&self, date: Date) -> LookupError {
        LookupError::OutOfRange {
            date,
            first: self.definition.covers.first,
            last: self.definition.covers.last,
        }
    }
}

impl<'a> Outcome<'a> {
    fn apply(&mut self, effect: &'a Effect, label: Option<&'a str>) {
        match effect {
            Effect::Closed => {
                self.hours = None;
                self.interruptions.clear();
            }
            Effect::Open(hours) => {
                self.hours = Some(hours);
                self.interruptions.clear();
            }
            Effect::Hours(hours) if self.hours.is_some() => self.hours = Some(hours),
            Effect::Interrupt { start, end } if self.hours.is_some() => {
                self.interruptions.push((*start, *end));
            }
            Effect::Hours(_) | Effect::Interrupt { .. } | Effect::Nothing => return,
        }
        self.reason = label;
    }
}

type ClockSpan = (DateTime, DateTime);

/// An end at or before the start falls on the next day.
fn clock_span(date: Date, start: Time, end: Time) -> Option<ClockSpan> {
    let last = if end <= start {
        date.tomorrow().ok()?
    } else {
        date
    };
    Some((date.to_datetime(start), last.to_datetime(end)))
}

fn without(spans: Vec<ClockSpan>, gap: &ClockSpan) -> Vec<ClockSpan> {
    spans
        .into_iter()
        .flat_map(|(start, end)| [(start, end.min(gap.0)), (start.max(gap.1), end)])
        .filter(|(start, end)| start < end)
        .collect()
}
