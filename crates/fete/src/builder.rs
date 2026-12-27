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

    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.definition.name = Some(name.into());
        self
    }

    pub fn aliases<S: Into<String>>(mut self, aliases: impl IntoIterator<Item = S>) -> Self {
        self.definition.aliases = aliases.into_iter().map(Into::into).collect();
        self
    }

    pub fn time_zone(mut self, time_zone: impl Into<String>) -> Self {
        self.definition.time_zone = time_zone.into();
        self
    }

    /// When extending, an unlimited range keeps the one being extended.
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

    /// Drops a rule added so far or one from the calendar being extended.
    pub fn remove_rule(mut self, id: impl Into<String>) -> Self {
        let id = id.into();
        let has_rule = |definition: &Definition| definition.rules.iter().any(|rule| rule.id == id);
        let is_own = has_rule(&self.definition);
        let is_inherited = self.parent.as_ref().is_some_and(has_rule);
        self.definition.rules.retain(|rule| rule.id != id);
        if is_inherited || !is_own {
            self.removed_rules.push(id);
        }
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
