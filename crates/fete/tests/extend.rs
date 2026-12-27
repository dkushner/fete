use fete::{Calendar, Effect, Hours, On, Rule, Schedule, ScheduleExt};
use jiff::civil::{Time, Weekday::*, date, time};

fn at(hour: i8) -> Time {
    time(hour, 0, 0, 0)
}

fn head_office() -> Calendar {
    Calendar::builder("head-office", "Europe/Paris")
        .covers(date(2020, 1, 1)..)
        .week([Monday, Tuesday, Wednesday, Thursday, Friday])
        .hours("default", [Hours::new("open", at(9), at(17))])
        .hours("short", [Hours::new("open", at(9), at(12))])
        .rule(Rule::new("new-year", On::yearly(1, 1), Effect::Closed))
        .rule(Rule::new("bastille", On::yearly(7, 14), Effect::Closed))
        .rule(Rule::new(
            "christmas-eve",
            On::yearly(12, 24),
            Effect::hours("short"),
        ))
        .except_named("Flood", [date(2026, 3, 10)], Effect::Closed)
        .build()
        .unwrap()
}

#[test]
fn keeps_what_it_does_not_change() {
    let branch = head_office()
        .extend("london")
        .time_zone("Europe/London")
        .hours("default", [Hours::new("open", at(8), at(18))])
        .remove_rule("bastille")
        .rule(Rule::new("boxing", On::yearly(12, 26), Effect::Closed))
        .build()
        .unwrap();

    assert_eq!(branch.id(), "london");
    assert_eq!(branch.time_zone().iana_name(), Some("Europe/London"));
    assert_eq!(branch.covers(), head_office().covers());

    let bastille = branch.day(date(2026, 7, 14)).unwrap();
    assert_eq!(bastille.spans()[0].start().hour(), 8);
    let christmas_eve = branch.day(date(2026, 12, 24)).unwrap();
    assert_eq!(christmas_eve.spans()[0].end().hour(), 12);
    for closed in [date(2027, 1, 1), date(2025, 12, 26), date(2026, 3, 10)] {
        assert!(!branch.is_open_on(closed).unwrap(), "{closed}");
    }
}

#[test]
fn only_removes_rules_that_exist() {
    let message = head_office()
        .extend("london")
        .remove_rule("easter")
        .build()
        .unwrap_err()
        .to_string();
    assert!(message.contains("`easter` cannot be removed"), "{message}");

    let message = Calendar::builder("alone", "UTC")
        .week([Monday])
        .hours("default", [Hours::new("open", at(9), at(17))])
        .remove_rule("bastille")
        .build()
        .unwrap_err()
        .to_string();
    assert!(message.contains("does not have it"), "{message}");
}

#[test]
fn a_builder_can_remove_or_replace_its_own_rules() {
    let builder = Calendar::builder("shop", "UTC")
        .week([Monday, Tuesday, Wednesday, Thursday, Friday])
        .hours("default", [Hours::new("open", at(9), at(17))])
        .rule(Rule::new("founding", On::yearly(3, 2), Effect::Closed))
        .remove_rule("founding");
    let removed = builder.clone().build().unwrap();
    assert!(removed.is_open_on(date(2026, 3, 2)).unwrap());

    let replaced = builder
        .rule(Rule::new("founding", On::yearly(3, 3), Effect::Closed))
        .build()
        .unwrap();
    assert!(replaced.is_open_on(date(2026, 3, 2)).unwrap());
    assert!(!replaced.is_open_on(date(2026, 3, 3)).unwrap());
}

#[test]
fn an_extending_builder_can_replace_and_then_remove_a_rule() {
    let bastille = date(2026, 7, 14);
    let moved = head_office()
        .extend("london")
        .remove_rule("bastille")
        .rule(Rule::new("bastille", On::yearly(7, 15), Effect::Closed));
    let calendar = moved.clone().build().unwrap();
    assert!(calendar.is_open_on(bastille).unwrap());
    assert!(!calendar.is_open_on(date(2026, 7, 15)).unwrap());

    let removed = moved.remove_rule("bastille").build().unwrap();
    assert!(removed.is_open_on(bastille).unwrap());
    assert!(removed.is_open_on(date(2026, 7, 15)).unwrap());
}

#[cfg(feature = "yaml")]
mod yaml {
    use super::*;

    const LONDON: &str = r#"
fete: 1
extends: head-office
remove: [bastille]
id: london
time_zone: Europe/London
hours:
  default:
    - spans:
        - { kind: cleaning, opens: day_before, start: "22:00", end: "02:00" }
        - { kind: open, start: "08:00", end: "18:00" }
rules:
  - { id: fair, date: { dates: [2026-05-06, 2027-05-05] }, effect: closed }
"#;

    fn find(id: &str) -> Option<Calendar> {
        Some(head_office()).filter(|calendar| calendar.id() == id)
    }

    #[test]
    fn extends_a_calendar_found_by_id() {
        let london = Calendar::from_yaml_with(LONDON, find).unwrap();
        let bastille = london.day(date(2026, 7, 14)).unwrap();
        let cleaning = &bastille.spans()[0];
        assert_eq!(cleaning.kind(), "cleaning");
        assert_eq!(cleaning.start().date(), date(2026, 7, 13));
        assert!(!london.is_open_on(date(2027, 5, 5)).unwrap());
        assert!(!london.is_open_on(date(2026, 3, 10)).unwrap());
    }

    #[test]
    fn rejects_mistakes() {
        for (from, to, expected) in [
            (
                "extends: head-office",
                "extends: elsewhere",
                "`elsewhere`, which was not found",
            ),
            ("extends: head-office\n", "", "`remove` needs `extends`"),
            ("[bastille]", "[easter]", "`easter` cannot be removed"),
            ("day_before", "yesterday", "unknown variant `yesterday`"),
        ] {
            assert!(LONDON.contains(from));
            let message = Calendar::from_yaml_with(&LONDON.replacen(from, to, 1), find)
                .unwrap_err()
                .to_string();
            assert!(message.contains(expected), "{message}");
        }
        let message = Calendar::from_yaml(LONDON).unwrap_err().to_string();
        assert!(message.contains("which was not found"), "{message}");
    }
}
