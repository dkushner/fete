use std::ops::RangeBounds;

use jiff::civil::{Date, Weekday};

use crate::{
    Calendar, DefinitionError, Effect, Hours, Rule,
    definition::{Definition, Exception},
    period::{Dated, Period},
};

/// Builds a [`Calendar`]. Start one with [`Calendar::builder`] or
/// [`Calendar::extend`].
///
/// A new calendar needs a week and a set of hours named `default`. An extended
/// one keeps whatever it does not set itself.
#[derive(Clone, Debug)]
pub struct Builder {
    definition: Definition,
    parent: Option<Definition>,
    removed_rules: Vec<String>,
}

impl Builder {
    pub(crate) fn new(id: String, time_zone: String) -> Self {
        Self {
            definition: Definition {
                id,
                time_zone,
                ..Definition::default()
            },
            parent: None,
            removed_rules: Vec::new(),
        }
    }

    pub(crate) fn extending(id: String, parent: Definition) -> Self {
        Self {
            parent: Some(parent),
            ..Self::new(id, String::new())
        }
    }

    /// Sets a display name. The id is used when there is none.
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.definition.name = Some(name.into());
        self
    }

    /// Sets other names for the calendar.
    pub fn aliases<S: Into<String>>(mut self, aliases: impl IntoIterator<Item = S>) -> Self {
        self.definition.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the IANA time zone, such as `Europe/Paris`.
    pub fn time_zone(mut self, time_zone: impl Into<String>) -> Self {
        self.definition.time_zone = time_zone.into();
        self
    }

    /// Limits the dates the calendar can answer for. Queries about other dates
    /// return [`LookupError::OutOfRange`](crate::LookupError::OutOfRange).
    ///
    /// When extending, an unlimited range keeps the one being extended.
    pub fn covers(mut self, range: impl RangeBounds<Date>) -> Self {
        self.definition.covers = Period::from_range(range);
        self
    }

    /// Kinds of hours that count as open. All of them do by default.
    ///
    /// Other kinds still appear in [`Day::spans`](crate::Day::spans).
    pub fn main_spans<S: Into<String>>(mut self, kinds: impl IntoIterator<Item = S>) -> Self {
        self.definition.main_spans = kinds.into_iter().map(Into::into).collect();
        self
    }

    /// Sets the weekdays that are normally open.
    pub fn week(self, open: impl IntoIterator<Item = Weekday>) -> Self {
        self.week_during(.., open)
    }

    /// Sets the open weekdays for part of the calendar's life.
    ///
    /// All the ranges together must cover every date once, in order.
    ///
    /// ```
    /// use fete::{Calendar, Hours, ScheduleExt};
    /// use jiff::civil::{Weekday::*, date, time};
    ///
    /// let cafe = Calendar::builder("cafe", "Europe/Rome")
    ///     .week_during(..date(2026, 5, 1), [Friday, Saturday])
    ///     .week_during(date(2026, 5, 1).., [Friday, Saturday, Sunday])
    ///     .hours("default", [Hours::new("open", time(8, 0, 0, 0), time(16, 0, 0, 0))])
    ///     .build()?;
    ///
    /// assert!(!cafe.is_open_on(date(2026, 4, 26))?);
    /// assert!(cafe.is_open_on(date(2026, 5, 3))?);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn week_during(
        mut self,
        range: impl RangeBounds<Date>,
        open: impl IntoIterator<Item = Weekday>,
    ) -> Self {
        self.definition.week.push(Dated {
            period: Period::from_range(range),
            value: open.into_iter().collect(),
        });
        self
    }

    /// Adds a named set of hours. Ordinary days use the set named `default`.
    ///
    /// Other sets are used on days when a rule or exception names them with
    /// [`Effect::hours`] or [`Effect::open`].
    pub fn hours(self, name: &str, spans: impl IntoIterator<Item = Hours>) -> Self {
        self.hours_during(name, .., spans)
    }

    /// Adds a named set of hours for part of the calendar's life.
    ///
    /// The ranges given for one name must cover every date once, in order.
    pub fn hours_during(
        mut self,
        name: &str,
        range: impl RangeBounds<Date>,
        spans: impl IntoIterator<Item = Hours>,
    ) -> Self {
        self.definition
            .hours
            .entry(name.to_owned())
            .or_default()
            .push(Dated {
                period: Period::from_range(range),
                value: spans.into_iter().collect(),
            });
        self
    }

    /// Rules apply in the order they are added.
    pub fn rule(mut self, rule: Rule) -> Self {
        self.definition.rules.push(rule);
        self
    }

    /// Drops a rule added so far or one from the calendar being extended.
    pub fn remove_rule(mut self, id: impl Into<String>) -> Self {
        let id = id.into();
        let is_own = self.definition.has_rule(&id);
        let is_inherited = self
            .parent
            .as_ref()
            .is_some_and(|parent| parent.has_rule(&id));
        self.definition.rules.retain(|rule| rule.id != id);
        if is_inherited || !is_own {
            self.removed_rules.push(id);
        }
        self
    }

    /// Changes single dates. Exceptions override rules.
    pub fn except(self, dates: impl IntoIterator<Item = Date>, effect: Effect) -> Self {
        self.push_exception(dates, None, effect)
    }

    /// Like [`except`](Self::except), with a name for
    /// [`Day::reason`](crate::Day::reason) to return.
    pub fn except_named(
        self,
        name: impl Into<String>,
        dates: impl IntoIterator<Item = Date>,
        effect: Effect,
    ) -> Self {
        self.push_exception(dates, Some(name.into()), effect)
    }

    /// Checks the calendar and finishes it.
    ///
    /// # Errors
    ///
    /// Returns an error when the parts do not fit together. Examples are a missing
    /// `default` set of hours, an unknown time zone, hours that overlap, or a rule
    /// that names hours the calendar does not have.
    pub fn build(self) -> Result<Calendar, DefinitionError> {
        let definition = match &self.parent {
            Some(parent) => self.definition.inherit(parent, &self.removed_rules)?,
            None => match self.removed_rules.first() {
                Some(id) => {
                    return Err(DefinitionError::new(format!(
                        "rule `{id}` cannot be removed because the calendar does not have it"
                    )));
                }
                None => self.definition,
            },
        };
        Calendar::from_definition(definition)
    }

    fn push_exception(
        mut self,
        dates: impl IntoIterator<Item = Date>,
        name: Option<String>,
        effect: Effect,
    ) -> Self {
        self.definition.exceptions.push(Exception {
            dates: dates.into_iter().collect(),
            name,
            effect,
        });
        self
    }
}
