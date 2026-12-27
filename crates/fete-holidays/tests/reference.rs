use std::{collections::BTreeMap, fs, path::Path};

use fete::{Calendar, Schedule};
use jiff::{ToSpan, civil::Date};

fn reference(id: &str) -> BTreeMap<Date, String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/reference")
        .join(format!("{id}.csv"));
    let csv = fs::read_to_string(path).unwrap_or_else(|_| panic!("{id} has no reference"));
    csv.lines()
        .skip(2)
        .map(|line| {
            let (date, name) = line.split_once(',').expect("a row has two fields");
            (date.parse().unwrap(), name.to_owned())
        })
        .collect()
}

fn differences(calendar: &Calendar) -> Vec<String> {
    let reference = reference(calendar.id());
    let (first, _) = reference.first_key_value().unwrap();
    let (last, _) = reference.last_key_value().unwrap();
    first
        .series(1.day())
        .take_while(|date| date <= last)
        .filter_map(|date| {
            let day = calendar.day(date).unwrap();
            let actual = day.reason();
            let expected = reference.get(&date);
            (actual.is_some() != expected.is_some() || (actual.is_some() && day.is_open())).then(
                || {
                    format!(
                        "{} {date}: {actual:?} instead of {expected:?}",
                        calendar.id()
                    )
                },
            )
        })
        .collect()
}

#[test]
fn every_calendar_has_the_holidays_in_its_reference() {
    let differences: Vec<String> = fete_holidays::all()
        .flat_map(|calendar| differences(&calendar))
        .collect();
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
