#![cfg(feature = "yaml")]

use fete::{Calendar, Effect, Hours, On, Rule, Schedule};
use jiff::civil::{Time, Weekday::*, date, time};

const LIBRARY: &str = include_str!("library.yaml");

fn at(hour: i8, minute: i8) -> Time {
    time(hour, minute, 0, 0)
}

#[test]
fn yaml_and_code_build_the_same_calendar() {
    let from_yaml = Calendar::from_yaml(LIBRARY).unwrap();
    let from_code = Calendar::builder("example.library", "America/Chicago")
        .name("Riverside Library")
        .covers(date(2025, 1, 1)..)
        .main_spans(["open"])
        .week([Tuesday, Wednesday, Thursday, Friday, Saturday])
        .hours("default", [Hours::new("open", at(10, 0), at(18, 0))])
        .hours("late", [Hours::new("open", at(10, 0), at(21, 0))])
        .hours("short", [Hours::new("open", at(10, 0), at(14, 0))])
        .rule(Rule::new(
            "late-thursday",
            On::weekly(Thursday),
            Effect::hours("late"),
        ))
        .rule(Rule::new(
            "saturday",
            On::weekly(Saturday),
            Effect::hours("short"),
        ))
        .rule(Rule::new(
            "thanksgiving",
            On::nth(4, Thursday, 11),
            Effect::Closed,
        ))
        .rule(Rule::new("christmas", On::yearly(12, 25), Effect::Closed))
        .except_named(
            "Summer reading launch",
            [date(2026, 6, 7)],
            Effect::open("short"),
        )
        .except_named(
            "Boiler failure",
            [date(2026, 3, 10)],
            Effect::interrupt(at(12, 0), at(15, 30)),
        )
        .build()
        .unwrap();
    assert_eq!(from_yaml.name(), from_code.name());
    let mut date = date(2025, 1, 1);
    while date.year() < 2028 {
        assert_eq!(from_yaml.day(date), from_code.day(date));
        date = date.tomorrow().unwrap();
    }
}

#[test]
fn rejects_mistakes() {
    for (from, to, expected) in [
        ("\"18:00\"", "1080", "expected a quoted time"),
        ("effect: closed", "effect: close", "expected `closed`"),
        ("nth: 4", "nth: 4, dya: 1", "unknown field `dya`"),
        ("nth: 4", "day: 4", "unknown combination"),
        ("fete: 1", "fete: 2", "version 2"),
        ("America/Chicago", "America/Chicgo", "America/Chicgo"),
        ("id: saturday", "id: late-thursday", "defined twice"),
    ] {
        assert!(LIBRARY.contains(from));
        let message = Calendar::from_yaml(&LIBRARY.replacen(from, to, 1))
            .unwrap_err()
            .to_string();
        assert!(message.contains(expected), "{message}");
    }
}
