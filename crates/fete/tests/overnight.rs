use fete::{Builder, Calendar, Effect, Hours, On, Opens, Rule, Schedule, ScheduleExt};
use jiff::{
    Timestamp,
    civil::{Date, Time, Weekday::*, date, time},
};

const FRIDAY: Date = date(2026, 1, 2);
const MONDAY: Date = date(2026, 1, 5);
const TUESDAY: Date = date(2026, 1, 6);

fn at(hour: i8) -> Time {
    time(hour, 0, 0, 0)
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn bakery(opens: Opens) -> Builder {
    Calendar::builder("bakery", "UTC")
        .week([Monday, Tuesday, Wednesday, Thursday, Friday])
        .hours(
            "default",
            [
                Hours::new("night", at(22), at(2)).opens(opens),
                Hours::new("day", at(8), at(12)),
            ],
        )
}

fn first_span(calendar: &Calendar, date: Date) -> (String, Timestamp, Timestamp) {
    let day = calendar.day(date).unwrap();
    let span = &day.spans()[0];
    (
        span.kind().to_owned(),
        span.start().timestamp(),
        span.end().timestamp(),
    )
}

#[test]
fn opens_on_an_earlier_day() {
    for (opens, start, end) in [
        (
            Opens::DayBefore,
            "2026-01-04T22:00:00Z",
            "2026-01-05T02:00:00Z",
        ),
        (
            Opens::PreviousOpenDay,
            "2026-01-02T22:00:00Z",
            "2026-01-03T02:00:00Z",
        ),
        (
            Opens::PreviousWeekDay,
            "2026-01-02T22:00:00Z",
            "2026-01-03T02:00:00Z",
        ),
    ] {
        let calendar = bakery(opens).build().unwrap();
        let expected = ("night".to_owned(), utc(start), utc(end));
        assert_eq!(first_span(&calendar, MONDAY), expected, "{opens:?}");
    }
}

#[test]
fn a_closed_day_moves_or_drops_the_night_after_it() {
    let closed_on_monday = |opens| {
        bakery(opens)
            .except([MONDAY], Effect::Closed)
            .build()
            .unwrap()
    };

    let day_before = closed_on_monday(Opens::DayBefore);
    assert_eq!(
        first_span(&day_before, TUESDAY).1,
        utc("2026-01-05T22:00:00Z")
    );

    let previous_open_day = closed_on_monday(Opens::PreviousOpenDay);
    assert_eq!(
        first_span(&previous_open_day, TUESDAY).1,
        utc("2026-01-02T22:00:00Z")
    );

    let previous_week_day = closed_on_monday(Opens::PreviousWeekDay);
    assert_eq!(first_span(&previous_week_day, TUESDAY).0, "day");
}

#[test]
fn answers_questions_during_the_night() {
    let calendar = bakery(Opens::PreviousOpenDay).build().unwrap();
    for (moment, is_open) in [
        ("2026-01-02T21:59:00Z", false),
        ("2026-01-02T22:00:00Z", true),
        ("2026-01-03T01:59:00Z", true),
        ("2026-01-03T02:00:00Z", false),
        ("2026-01-04T23:00:00Z", false),
    ] {
        assert_eq!(calendar.is_open_at(utc(moment)), Ok(is_open), "{moment}");
    }

    let friday_night = utc("2026-01-02T23:00:00Z");
    let close = calendar.next_close(friday_night).unwrap();
    let open = calendar.next_open(friday_night).unwrap();
    assert_eq!(close.timestamp(), utc("2026-01-03T02:00:00Z"));
    assert_eq!(open.timestamp(), utc("2026-01-05T08:00:00Z"));

    let friday_afternoon = utc("2026-01-02T15:00:00Z");
    let open = calendar.next_open(friday_afternoon).unwrap();
    assert_eq!(open.timestamp(), utc("2026-01-02T22:00:00Z"));
}

#[test]
fn nights_around_the_edge_of_coverage() {
    let calendar = bakery(Opens::DayBefore)
        .covers(FRIDAY..=TUESDAY)
        .build()
        .unwrap();
    assert_eq!(first_span(&calendar, FRIDAY).1, utc("2026-01-01T22:00:00Z"));

    let after_the_last_day = utc("2026-01-06T23:00:00Z");
    assert_eq!(calendar.is_open_at(after_the_last_day), Ok(false));
    assert!(calendar.next_open(after_the_last_day).is_err());
}

#[test]
fn interruptions_cut_the_night_after_midnight() {
    let calendar = bakery(Opens::DayBefore)
        .except([TUESDAY], Effect::interrupt(at(1), at(9)))
        .build()
        .unwrap();
    let day = calendar.day(TUESDAY).unwrap();
    let spans: Vec<_> = day
        .spans()
        .iter()
        .map(|span| (span.start().timestamp(), span.end().timestamp()))
        .collect();
    assert_eq!(
        spans,
        [
            (utc("2026-01-05T22:00:00Z"), utc("2026-01-06T01:00:00Z")),
            (utc("2026-01-06T09:00:00Z"), utc("2026-01-06T12:00:00Z")),
        ]
    );
}

#[test]
fn a_night_must_end_before_the_day_starts() {
    let message = bakery(Opens::DayBefore)
        .hours(
            "late",
            [
                Hours::new("night", at(22), at(9)).opens(Opens::DayBefore),
                Hours::new("day", at(8), at(12)),
            ],
        )
        .build()
        .unwrap_err()
        .to_string();
    assert!(message.contains("overlap"), "{message}");
}

#[test]
fn rules_can_list_their_dates() {
    let calendar = bakery(Opens::DayBefore)
        .rule(Rule::new(
            "festival",
            On::dates([date(2026, 2, 17), date(2027, 2, 8)]),
            Effect::Closed,
        ))
        .build()
        .unwrap();
    assert!(!calendar.is_open_on(date(2026, 2, 17)).unwrap());
    assert!(calendar.is_open_on(date(2027, 2, 17)).unwrap());
    let festival = calendar.day(date(2027, 2, 8)).unwrap();
    assert_eq!(festival.reason(), Some("festival"));

    let message = bakery(Opens::DayBefore)
        .rule(Rule::new("empty", On::dates([]), Effect::Closed))
        .build()
        .unwrap_err()
        .to_string();
    assert!(message.contains("has no dates"), "{message}");
}

#[test]
fn neighbouring_days_must_not_overlap() {
    let open_late = [Hours::new("late", at(9), at(23))];
    let builder = bakery(Opens::DayBefore).hours("late", open_late);
    let late_on = |weekday| {
        let rule = Rule::new("late", On::weekly(weekday), Effect::hours("late"));
        builder.clone().rule(rule).build()
    };

    let message = late_on(Thursday).unwrap_err().to_string();
    assert!(message.contains("overlap"), "{message}");
    assert!(late_on(Friday).is_ok());
}
