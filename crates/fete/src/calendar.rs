use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, PoisonError, RwLock},
};

use jiff::{
    ToSpan, ZonedDateTime,
    civil::{Date, Time},
    tz::TimeZone,
};

use crate::{
    Builder, Day, DefinitionError, Effect, Hours, LookupError, Schedule, Span,
    definition::Definition,
    period::in_force,
    resolve::{Decision, Year, resolve_year, week_is_open},
    validate::validate,
};

/// A calendar built in code or loaded from YAML. Clones share their data.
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
    pub fn builder(id: impl Into<String>, time_zone: impl Into<String>) -> Builder {
        Builder::new(id.into(), time_zone.into())
    }

    #[cfg(feature = "yaml")]
    pub fn from_yaml(yaml: &str) -> Result<Self, DefinitionError> {
        Self::from_definition(crate::yaml::parse(yaml)?)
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
        Ok(Self {
            inner: Arc::new(Inner {
                definition,
                time_zone,
                exceptions,
                years: RwLock::default(),
            }),
        })
    }

    pub fn id(&self) -> &str {
        &self.inner.definition.id
    }

    pub fn name(&self) -> &str {
        let definition = &self.inner.definition;
        definition.name.as_ref().unwrap_or(&definition.id)
    }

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
        let year = self.inner.year(date.year());
        self.inner.day(date, year.get(&date))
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

    fn day(&self, date: Date, decision: Option<&Decision>) -> Result<Day, LookupError> {
        let mut outcome = Outcome {
            hours: week_is_open(&self.definition, date).then_some("default"),
            interruptions: Vec::new(),
            reason: None,
        };
        if let Some(decision) = decision {
            self.apply_rules(decision, &mut outcome);
        }
        self.apply_exceptions(date, &mut outcome);
        let spans = match outcome.hours {
            Some(hours) => self.spans(date, hours, &outcome.interruptions)?,
            None => Vec::new(),
        };
        Ok(Day::new(date, spans, outcome.reason.map(Into::into)))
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
        let mut hours = hours.to_vec();
        for &(start, end) in interruptions {
            hours = hours
                .iter()
                .flat_map(|span| without(span, start, end))
                .collect();
        }
        let main = &self.definition.main_spans;
        let mut spans = Vec::with_capacity(hours.len());
        for hours in hours {
            let is_main = main.is_empty() || main.iter().any(|kind| **kind == *hours.kind);
            let start = self.instant(date, hours.start)?;
            let end = self.end_instant(date, hours.end)?;
            if start < end {
                spans.push(Span::new(hours.kind, start, end, is_main));
            }
        }
        Ok(spans)
    }

    fn instant(&self, date: Date, time: Time) -> Result<ZonedDateTime, LookupError> {
        date.to_datetime(time)
            .to_zoned_datetime(self.time_zone.clone())
            .map_err(|_| self.out_of_range(date))
    }

    fn end_instant(&self, date: Date, end: Time) -> Result<ZonedDateTime, LookupError> {
        if end != Time::midnight() {
            return self.instant(date, end);
        }
        let next = date
            .checked_add(1.day())
            .map_err(|_| self.out_of_range(date))?;
        self.instant(next, end)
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

fn without(span: &Hours, start: Time, end: Time) -> Vec<Hours> {
    let before = (span.start < start).then(|| Hours {
        end: earliest_end(span.end, start),
        ..span.clone()
    });
    let resumes = end != Time::midnight() && (span.end == Time::midnight() || end < span.end);
    let after = resumes.then(|| Hours {
        start: span.start.max(end),
        ..span.clone()
    });
    before.into_iter().chain(after).collect()
}

fn earliest_end(left: Time, right: Time) -> Time {
    if left == Time::midnight() {
        right
    } else {
        left.min(right)
    }
}
