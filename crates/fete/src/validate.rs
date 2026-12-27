use std::collections::HashSet;

use jiff::{SignedDuration, ToSpan, civil::Time};

use crate::{
    DefinitionError, Effect, Hours, Move, On, Opens,
    definition::Definition,
    period::{Dated, Period},
};

const MAX_DAYS: u16 = 366;

type Check = Result<(), DefinitionError>;

pub(crate) fn validate(definition: &Definition) -> Check {
    ensure(!definition.id.is_empty(), || "id is empty".into())?;
    ensure(!definition.covers.is_empty(), || {
        "coverage ends before it starts".into()
    })?;
    ensure(!definition.time_zone.is_empty(), || {
        "time zone is missing".into()
    })?;
    check_periods("week", &definition.week, definition.covers)?;
    check_hours(definition)?;
    check_rules(definition)?;
    for exception in &definition.exceptions {
        let label = match (&exception.name, exception.dates.first()) {
            (Some(name), _) => format!("exception `{name}`"),
            (None, Some(date)) => format!("exception on {date}"),
            (None, None) => "exception".into(),
        };
        ensure(!exception.dates.is_empty(), || {
            format!("{label} has no dates")
        })?;
        check_effect(&label, &exception.effect, definition)?;
    }
    Ok(())
}

fn check_hours(definition: &Definition) -> Check {
    ensure(definition.hours.contains_key("default"), || {
        "hours need a set named `default`".into()
    })?;
    for (name, periods) in &definition.hours {
        check_periods(&format!("hours `{name}`"), periods, definition.covers)?;
        for period in periods {
            check_spans(name, &period.value)?;
        }
    }
    for kind in &definition.main_spans {
        let used = definition
            .hours
            .values()
            .flatten()
            .flat_map(|period| &period.value)
            .any(|span| *span.kind == **kind);
        ensure(used, || {
            format!("main span `{kind}` is not used by any hours")
        })?;
    }
    Ok(())
}

fn check_spans(name: &str, spans: &[Hours]) -> Check {
    ensure(!spans.is_empty(), || {
        format!("hours `{name}` have no spans")
    })?;
    for span in spans {
        let valid = span.opens != Opens::SameDay || ends_after(span.start, span.end);
        ensure(valid, || {
            format!(
                "hours `{name}` have a span that ends at or before its start of {}",
                span.start
            )
        })?;
    }
    for pair in spans.windows(2) {
        ensure(clock_range(&pair[0]).1 <= clock_range(&pair[1]).0, || {
            format!("hours `{name}` have spans that overlap or are out of order")
        })?;
    }
    Ok(())
}

fn check_rules(definition: &Definition) -> Check {
    let mut seen = HashSet::new();
    for rule in &definition.rules {
        let label = format!("rule `{}`", rule.id);
        check_occurrence(&label, &rule.on, &seen)?;
        for to in rule.observe.values() {
            if let Move::Days(days) = to {
                check_days(&label, *days)?;
            }
        }
        ensure(!rule.period.is_empty(), || {
            format!("{label} ends before it starts")
        })?;
        check_effect(&label, &rule.effect, definition)?;
        ensure(seen.insert(rule.id.as_str()), || {
            format!("{label} is defined twice")
        })?;
    }
    Ok(())
}

fn check_occurrence(label: &str, on: &On, earlier: &HashSet<&str>) -> Check {
    match on {
        On::Yearly { month, day } => {
            let longest = match month {
                2 => 29,
                4 | 6 | 9 | 11 => 30,
                _ => 31,
            };
            check_month(label, *month)?;
            ensure((1..=longest).contains(day), || {
                format!("{label} uses day {day}, which month {month} never has")
            })
        }
        On::NthWeekday { nth, month, .. } => {
            check_month(label, *month)?;
            ensure(*nth != 0 && nth.unsigned_abs() <= 5, || {
                format!("{label} needs an `nth` from 1 to 5 or -1 to -5")
            })
        }
        On::Easter { days, .. } => check_days(label, *days),
        On::Relative { rule, days } => {
            check_days(label, *days)?;
            ensure(earlier.contains(rule.as_str()), || {
                format!("{label} refers to `{rule}`, which is not an earlier rule")
            })
        }
        On::Dates(dates) => ensure(!dates.is_empty(), || format!("{label} has no dates")),
        On::Weekly(_) | On::Custom(_) => Ok(()),
    }
}

fn check_effect(label: &str, effect: &Effect, definition: &Definition) -> Check {
    match effect {
        Effect::Open(name) | Effect::Hours(name) => {
            ensure(definition.hours.contains_key(name), || {
                format!("{label} uses hours `{name}`, which are not defined")
            })
        }
        Effect::Interrupt { start, end } => ensure(ends_after(*start, *end), || {
            format!("{label} has an interruption that ends before it starts")
        }),
        Effect::Closed | Effect::Nothing => Ok(()),
    }
}

fn check_periods<T>(label: &str, entries: &[Dated<T>], covers: Period) -> Check {
    let (Some(first), Some(last)) = (entries.first(), entries.last()) else {
        return Err(DefinitionError::new(format!("{label} is missing")));
    };
    let starts = first
        .period
        .first
        .is_none_or(|date| covers.first.is_some_and(|covered| date <= covered));
    let ends = last
        .period
        .last
        .is_none_or(|date| covers.last.is_some_and(|covered| covered <= date));
    let continuous = entries.windows(2).all(|pair| {
        matches!(
            (pair[0].period.last, pair[1].period.first),
            (Some(last), Some(first)) if last.checked_add(1.day()).is_ok_and(|next| next == first)
        )
    });
    let forward = entries.iter().all(|entry| !entry.period.is_empty());
    ensure(starts && ends && continuous && forward, || {
        format!("{label} must cover every date once, in order")
    })
}

fn check_month(label: &str, month: i8) -> Check {
    ensure((1..=12).contains(&month), || {
        format!("{label} uses month {month}")
    })
}

fn check_days(label: &str, days: i16) -> Check {
    ensure(days.unsigned_abs() <= MAX_DAYS, || {
        format!("{label} moves by more than {MAX_DAYS} days")
    })
}

/// Whether some day could open before the previous one has closed, going by the
/// clock alone.
pub(crate) fn may_overlap(definition: &Definition) -> bool {
    let ranges = || {
        let periods = definition.hours.values().flatten();
        periods.flat_map(|dated| &dated.value).map(clock_range)
    };
    let earliest_start = ranges().map(|(start, _)| start).min();
    let latest_end = ranges().map(|(_, end)| end).max();
    earliest_start
        .zip(latest_end)
        .is_some_and(|(start, end)| end - SignedDuration::from_hours(24) > start)
}

/// Start and end counted from the midnight that begins the day before.
fn clock_range(span: &Hours) -> (SignedDuration, SignedDuration) {
    let since_midnight = |time: Time| time.duration_since(Time::midnight());
    let day = SignedDuration::from_hours(24);
    let opening_day = match span.opens {
        Opens::SameDay => day,
        _ => SignedDuration::ZERO,
    };
    let start = opening_day + since_midnight(span.start);
    let end = opening_day + since_midnight(span.end);
    (start, if end <= start { end + day } else { end })
}

fn ends_after(start: Time, end: Time) -> bool {
    end == Time::midnight() || start < end
}

fn ensure(condition: bool, message: impl FnOnce() -> String) -> Check {
    if condition {
        Ok(())
    } else {
        Err(DefinitionError::new(message()))
    }
}
