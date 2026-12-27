use std::collections::{BTreeSet, HashMap};

use jiff::{ToSpan, civil::Date};

use crate::{
    Effect, Move, On, Rule, definition::Definition, easter::easter_sunday, period::in_force,
};

pub(crate) const MOVE_LIMIT: usize = 366;

/// Rule indexes that decide one day.
#[derive(Clone, Debug, Default)]
pub(crate) struct Decision {
    pub closed: Option<usize>,
    pub open: Option<usize>,
    pub hours: Option<usize>,
    pub interruptions: Vec<usize>,
}

pub(crate) type Year = HashMap<Date, Decision>;

/// Neighbouring years are included because a rule can move across New Year.
pub(crate) fn resolve_year(definition: &Definition, year: i16) -> Year {
    let mut decisions = Year::new();
    let mut closed = BTreeSet::new();
    let mut observed: HashMap<&str, Vec<Date>> = HashMap::new();
    for (index, rule) in definition.rules.iter().enumerate() {
        let dates: Vec<Date> = occurrences(rule, year, &observed)
            .into_iter()
            .filter(|&date| applies(rule, date))
            .filter_map(|date| observe(definition, rule, date, &closed))
            .collect();
        for &date in &dates {
            let decision = decisions.entry(date).or_default();
            match rule.effect {
                Effect::Closed => {
                    decision.closed.get_or_insert(index);
                    closed.insert(date);
                }
                Effect::Open(_) => decision.open = Some(index),
                Effect::Hours(_) => decision.hours = Some(index),
                Effect::Interrupt { .. } => decision.interruptions.push(index),
                Effect::Nothing => {}
            }
        }
        observed.insert(&rule.id, dates);
    }
    decisions.retain(|date, _| date.year() == year);
    decisions
}

pub(crate) fn week_is_open(definition: &Definition, date: Date) -> bool {
    in_force(&definition.week, date).is_some_and(|open| open.contains(&date.weekday()))
}

fn occurrences(rule: &Rule, year: i16, observed: &HashMap<&str, Vec<Date>>) -> Vec<Date> {
    if let On::Relative { rule, days } = &rule.on {
        return observed[rule.as_str()]
            .iter()
            .filter_map(|date| date.checked_add(i32::from(*days).days()).ok())
            .collect();
    }
    (year.saturating_sub(1)..=year.saturating_add(1))
        .flat_map(|year| in_year(&rule.on, year))
        .collect()
}

fn in_year(on: &On, year: i16) -> Vec<Date> {
    let date = match on {
        On::Yearly { month, day } => Date::new(year, *month, *day).ok(),
        On::NthWeekday {
            nth,
            weekday,
            month,
        } => Date::new(year, *month, 1)
            .and_then(|first| first.nth_weekday_of_month(*nth, *weekday))
            .ok(),
        On::Easter { kind, days } => easter_sunday(*kind, year)
            .and_then(|sunday| sunday.checked_add(i32::from(*days).days()).ok()),
        On::Weekly(weekday) => {
            return Date::new(year, 1, 1)
                .map(|first| {
                    first
                        .series(1.day())
                        .take_while(|date| date.year() == year)
                        .filter(|date| date.weekday() == *weekday)
                        .collect()
                })
                .unwrap_or_default();
        }
        On::Dates(dates) => {
            return dates
                .iter()
                .copied()
                .filter(|date| date.year() == year)
                .collect();
        }
        On::Custom(dates) => return dates(year),
        On::Relative { .. } => None,
    };
    date.into_iter().collect()
}

fn applies(rule: &Rule, date: Date) -> bool {
    rule.period.contains(date)
        && !rule.except_years.contains(&date.year())
        && rule
            .weekdays
            .as_ref()
            .is_none_or(|weekdays| weekdays.contains(&date.weekday()))
}

fn observe(
    definition: &Definition,
    rule: &Rule,
    date: Date,
    closed: &BTreeSet<Date>,
) -> Option<Date> {
    let is_open = |date: &Date| week_is_open(definition, *date) && !closed.contains(date);
    match rule.observe.get(&date.weekday().to_monday_zero_offset()) {
        None => Some(date),
        Some(Move::Days(days)) => date.checked_add(i32::from(*days).days()).ok(),
        Some(Move::NextOpen) => date.series(1.day()).take(MOVE_LIMIT).find(is_open),
        Some(Move::PreviousOpen) => date.series(-1.day()).take(MOVE_LIMIT).find(is_open),
    }
}
