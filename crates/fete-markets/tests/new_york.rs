use fete::{LookupError, Schedule, ScheduleExt};
use fete_markets::new_york;
use jiff::{SignedDuration, Timestamp, civil::date};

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
