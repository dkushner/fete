use std::collections::HashMap;

use fete::{LookupError, Schedule, ScheduleExt};
use fete_markets::new_york;
use jiff::{
    SignedDuration, Timestamp,
    civil::{Date, Weekday, date},
};

fn reference() -> HashMap<Date, Option<(String, String)>> {
    include_str!("reference/new_york.csv")
        .lines()
        .skip(2)
        .map(|line| {
            let fields: Vec<&str> = line.split(',').collect();
            let hours = (fields[1] != "closed").then(|| (fields[1].into(), fields[2].into()));
            (fields[0].parse().unwrap(), hours)
        })
        .collect()
}

#[test]
fn matches_the_reference_on_every_day() {
    let calendar = new_york();
    let unusual = reference();
    let ordinary = Some(("09:30".to_owned(), "16:00".to_owned()));
    let mut date = date(1998, 1, 1);
    while date.year() < 2028 {
        let weekend = matches!(date.weekday(), Weekday::Saturday | Weekday::Sunday);
        let expected = match unusual.get(&date) {
            Some(hours) => hours.clone(),
            None if weekend => None,
            None => ordinary.clone(),
        };
        let day = calendar.day(date).unwrap();
        let actual = day.main_spans().next().map(|span| {
            (
                span.start().strftime("%H:%M").to_string(),
                span.end().strftime("%H:%M").to_string(),
            )
        });
        assert_eq!(actual, expected, "{date}");
        date = date.tomorrow().unwrap();
    }
}

#[test]
fn follows_daylight_saving_time() {
    let calendar = new_york();
    for (day, open) in [
        (date(2026, 3, 6), "2026-03-06T14:30:00Z"),
        (date(2026, 3, 9), "2026-03-09T13:30:00Z"),
    ] {
        let day = calendar.day(day).unwrap();
        let start = day.main_spans().next().unwrap().start().timestamp();
        assert_eq!(start, open.parse::<Timestamp>().unwrap());
    }
}

#[test]
fn separates_extended_hours() {
    let calendar = new_york();
    let day = calendar.day(date(2026, 11, 27)).unwrap();
    let kinds: Vec<&str> = day.spans().iter().map(|span| span.kind()).collect();
    assert_eq!(kinds, ["pre", "regular", "post"]);
    assert_eq!(day.spans()[2].end().hour(), 17);
    assert_eq!(day.reason(), Some("black-friday"));

    let before_open = "2026-11-27T13:00:00Z".parse().unwrap();
    assert!(!calendar.is_open_at(before_open).unwrap());
}

#[test]
fn explains_closures() {
    let calendar = new_york();
    let day = calendar.day(date(2012, 10, 29)).unwrap();
    assert!(!day.is_open());
    assert_eq!(day.reason(), Some("Hurricane Sandy"));
}

#[test]
fn slots_cover_a_week_with_a_holiday_and_an_early_close() {
    let calendar = new_york();
    let week = date(2026, 11, 23)..=date(2026, 11, 27);
    let slots = calendar.slots(week, SignedDuration::from_mins(15)).unwrap();
    assert_eq!(slots.count(), 3 * 26 + 14);
}

#[test]
fn rejects_dates_before_coverage() {
    let calendar = new_york();
    assert!(matches!(
        calendar.day(date(1997, 12, 31)),
        Err(LookupError::OutOfRange { .. })
    ));
    assert!(calendar.open_days(date(1997, 1, 1)..).is_err());
}
