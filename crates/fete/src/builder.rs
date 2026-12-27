use std::ops::RangeBounds;

use jiff::civil::{Date, Weekday};

use crate::{
    Calendar, DefinitionError, Effect, Hours, Rule,
    definition::{Definition, Exception},
    period::{Dated, Period},
};

#[derive(Clone, Debug)]
pub struct Builder {
    definition: Definition,
}

impl Builder {
    pub(crate) fn new(id: String, time_zone: String) -> Self {
        Self {
            definition: Definition {
                id,
                time_zone,
                ..Definition::default()
            },
        }
    }

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.definition.name = Some(name.into());
        self
    }

    pub fn aliases<S: Into<String>>(mut self, aliases: impl IntoIterator<Item = S>) -> Self {
        self.definition.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    pub fn covers(mut self, range: impl RangeBounds<Date>) -> Self {
        self.definition.covers = Period::from_range(range);
        self
    }

    /// Kinds of hours that count as open. All of them do by default.
    pub fn main_spans<S: Into<String>>(mut self, kinds: impl IntoIterator<Item = S>) -> Self {
        self.definition.main_spans = kinds.into_iter().map(Into::into).collect();
        self
    }

    pub fn week(self, open: impl IntoIterator<Item = Weekday>) -> Self {
        self.week_during(.., open)
    }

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
    pub fn hours(self, name: &str, spans: impl IntoIterator<Item = Hours>) -> Self {
        self.hours_during(name, .., spans)
    }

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

    /// Exceptions override rules.
    pub fn except(self, dates: impl IntoIterator<Item = Date>, effect: Effect) -> Self {
        self.push_exception(dates, None, effect)
    }

    pub fn except_named(
        self,
        name: impl Into<String>,
        dates: impl IntoIterator<Item = Date>,
        effect: Effect,
    ) -> Self {
        self.push_exception(dates, Some(name.into()), effect)
    }

    pub fn build(self) -> Result<Calendar, DefinitionError> {
        Calendar::from_definition(self.definition)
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
