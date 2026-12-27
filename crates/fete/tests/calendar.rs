use fete::{Calendar, Easter, Effect, Hours, LookupError, Move, On, Rule, Schedule, ScheduleExt};
use jiff::{
    SignedDuration, Timestamp,
    civil::{Date, Time, Weekday::*, date, time},
};

const WORKDAYS: [jiff::civil::Weekday; 5] = [Monday, Tuesday, Wednesday, Thursday, Friday];

fn at(hour: i8) -> Time {
    time(hour, 0, 0, 0)
}

fn utc(text: &str) -> Timestamp {
    text.parse().unwrap()
}

fn office() -> fete::Builder {
    Calendar::builder("office", "UTC")
        .covers(date(2020, 1, 1)..)
        .week(WORKDAYS)
        .hours("default", [Hours::new("open", at(9), at(17))])
}

fn closed_days(calendar: &Calendar, first: Date, last: Date) -> Vec<Date> {
    let mut dates = Vec::new();
    let mut date = first;
    while date <= last {
        if WORKDAYS.contains(&date.weekday()) && !calendar.is_open_on(date).unwrap() {
            dates.push(date);
        }
        date = date.tomorrow().unwrap();
    }
    dates
}

#[test]
fn iterates_from_both_ends() {
    let calendar = office().build().unwrap();
    let mut days = calendar
        .open_days(date(2026, 1, 2)..date(2026, 1, 7))
        .unwrap()
        .map(|day| day.date());
    assert_eq!(days.next(), Some(date(2026, 1, 2)));
    assert_eq!(days.next_back(), Some(date(2026, 1, 6)));
    assert_eq!(days.next(), Some(date(2026, 1, 5)));
    assert_eq!(days.next(), None);
    assert_eq!(days.next_back(), None);
}

#[test]
fn finds_neighbouring_open_days() {
    let calendar = office().build().unwrap();
    let friday = date(2026, 1, 2);
    let monday = date(2026, 1, 5);
    assert_eq!(calendar.next_open_day(friday), Ok(monday));
    assert_eq!(calendar.previous_open_day(monday), Ok(friday));
}

#[test]
fn finds_the_next_open_and_close() {
    let calendar = office().build().unwrap();
    let during_friday = utc("2026-01-02T12:00:00Z");
    let open = calendar.next_open(during_friday).unwrap();
    let close = calendar.next_close(during_friday).unwrap();
    assert_eq!(open.timestamp(), utc("2026-01-05T09:00:00Z"));
    assert_eq!(close.timestamp(), utc("2026-01-02T17:00:00Z"));

    let at_close = utc("2026-01-02T17:00:00Z");
    assert!(!calendar.is_open_at(at_close).unwrap());
    let following = calendar.next_close(at_close).unwrap();
    assert_eq!(following.timestamp(), utc("2026-01-05T17:00:00Z"));
}

#[test]
fn joins_spans_that_touch() {
    let calendar = Calendar::builder("night-shift", "UTC")
        .covers(date(2026, 1, 1)..=date(2026, 1, 31))
        .week([Monday, Tuesday])
        .hours("default", [Hours::new("open", at(0), Time::midnight())])
        .build()
        .unwrap();
    let monday_noon = utc("2026-01-05T12:00:00Z");
    let close = calendar.next_close(monday_noon).unwrap();
    let open = calendar.next_open(monday_noon).unwrap();
    assert_eq!(close.timestamp(), utc("2026-01-07T00:00:00Z"));
    assert_eq!(open.timestamp(), utc("2026-01-12T00:00:00Z"));
}

#[test]
fn a_calendar_that_never_closes_has_no_next_close() {
    let calendar = Calendar::builder("always", "UTC")
        .week([
            Monday, Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday,
        ])
        .hours("default", [Hours::new("open", at(0), Time::midnight())])
        .build()
        .unwrap();
    let now = utc("2026-01-05T12:00:00Z");
    assert_eq!(calendar.next_close(now), Err(LookupError::NotFound));
    assert_eq!(calendar.next_open(now), Err(LookupError::NotFound));

    let january = calendar
        .extend("january")
        .covers(date(2026, 1, 1)..=date(2026, 1, 31))
        .build()
        .unwrap();
    assert!(matches!(
        january.next_close(now),
        Err(LookupError::OutOfRange { .. })
    ));
}

#[test]
fn moved_holidays_skip_days_already_closed() {
    let calendar = office()
        .rule(
            Rule::new("boxing", On::yearly(12, 26), Effect::Closed)
                .observe(Saturday, Move::NextOpen)
                .observe(Sunday, Move::Days(2)),
        )
        .rule(
            Rule::new("christmas", On::yearly(12, 25), Effect::Closed)
                .observe(Saturday, Move::NextOpen)
                .observe(Sunday, Move::NextOpen),
        )
        .build()
        .unwrap();
    for (year, expected) in [
        (2020, [25, 28]),
        (2021, [27, 28]),
        (2022, [26, 27]),
        (2023, [25, 26]),
    ] {
        let expected = expected.map(|day| date(year, 12, day));
        let actual = closed_days(&calendar, date(year, 12, 20), date(year, 12, 31));
        assert_eq!(actual, expected);
    }
}

#[test]
fn a_rule_can_move_across_new_year() {
    let calendar = office()
        .rule(
            Rule::new("new-year", On::yearly(1, 1), Effect::Closed)
                .observe(Saturday, Move::Days(-1)),
        )
        .build()
        .unwrap();
    assert!(!calendar.is_open_on(date(2021, 12, 31)).unwrap());
}

#[test]
fn a_move_sees_closures_in_the_next_year() {
    let calendar = office()
        .rule(Rule::new("new-year", On::yearly(1, 1), Effect::Closed))
        .rule(
            Rule::new("year-end", On::yearly(12, 31), Effect::Closed)
                .observe(Sunday, Move::NextOpen),
        )
        .build()
        .unwrap();
    assert!(!calendar.is_open_on(date(2024, 1, 2)).unwrap());
}

#[test]
fn closures_beat_hours_and_exceptions_beat_both() {
    let holiday = date(2026, 5, 1);
    let calendar = office()
        .hours("short", [Hours::new("open", at(9), at(12))])
        .rule(Rule::new("holiday", On::yearly(5, 1), Effect::Closed))
        .rule(Rule::new("short", On::yearly(5, 1), Effect::hours("short")));
    let closed = calendar.clone().build().unwrap();
    assert!(!closed.is_open_on(holiday).unwrap());

    let still_closed = calendar
        .clone()
        .except([holiday], Effect::hours("short"))
        .build()
        .unwrap();
    assert!(!still_closed.is_open_on(holiday).unwrap());

    let reopened = calendar
        .except_named("Stocktake", [holiday], Effect::open("short"))
        .build()
        .unwrap();
    let day = reopened.day(holiday).unwrap();
    assert_eq!(day.spans()[0].end().hour(), 12);
    assert_eq!(day.reason(), Some("Stocktake"));
}

#[test]
fn interruptions_split_a_day() {
    let outage = date(2026, 3, 10);
    let calendar = office()
        .except([outage], Effect::interrupt(at(12), at(15)))
        .build()
        .unwrap();
    let day = calendar.day(outage).unwrap();
    let hours: Vec<_> = day
        .spans()
        .iter()
        .map(|span| (span.start().hour(), span.end().hour()))
        .collect();
    assert_eq!(hours, [(9, 12), (15, 17)]);
}

#[test]
fn hours_and_weeks_change_over_time() {
    let change = date(2026, 1, 5);
    let calendar = Calendar::builder("tel-aviv", "Asia/Jerusalem")
        .week_during(..change, [Sunday, Monday, Tuesday, Wednesday, Thursday])
        .week_during(change.., WORKDAYS)
        .hours_during("default", ..change, [Hours::new("open", at(10), at(17))])
        .hours_during("default", change.., [Hours::new("open", at(10), at(18))])
        .build()
        .unwrap();
    assert!(calendar.is_open_on(date(2026, 1, 4)).unwrap());
    assert!(!calendar.is_open_on(date(2026, 1, 11)).unwrap());
    let day = calendar.day(date(2026, 1, 9)).unwrap();
    assert_eq!(day.spans()[0].end().hour(), 18);
}

#[test]
fn custom_and_relative_rules() {
    let calendar = office()
        .rule(Rule::new(
            "founders-day",
            On::custom(|year| Date::new(year, 6, 10)),
            Effect::Nothing,
        ))
        .rule(Rule::new(
            "day-after",
            On::relative("founders-day", 1),
            Effect::Closed,
        ))
        .rule(Rule::new(
            "easter-monday",
            On::easter(Easter::Western, 1),
            Effect::Closed,
        ))
        .build()
        .unwrap();
    let closed = closed_days(&calendar, date(2026, 1, 1), date(2026, 12, 31));
    assert_eq!(closed, [date(2026, 4, 6), date(2026, 6, 11)]);
}

#[test]
fn slots_keep_or_drop_the_remainder() {
    let calendar = office().build().unwrap();
    let monday = date(2026, 1, 5);
    let three_hours = SignedDuration::from_hours(3);
    let slots = || calendar.slots(monday..=monday, three_hours).unwrap();
    let ends: Vec<_> = slots().map(|slot| slot.end.hour()).collect();
    assert_eq!(ends, [12, 15, 17]);
    assert_eq!(slots().whole_only().count(), 2);
    assert_eq!(
        calendar.slots(.., SignedDuration::ZERO).unwrap_err(),
        LookupError::StepNotPositive
    );
}

#[test]
fn coverage_is_enforced_at_both_ends() {
    let calendar = office()
        .covers(date(2026, 1, 1)..date(2027, 1, 1))
        .build()
        .unwrap();
    assert!(calendar.day(date(2025, 12, 31)).is_err());
    assert!(calendar.day(date(2027, 1, 1)).is_err());
    assert_eq!(calendar.open_days(..).unwrap().count(), 261);
    let last_day = utc("2026-12-31T12:00:00Z");
    assert!(calendar.next_close(last_day).is_ok());
    assert!(calendar.next_open(last_day).is_err());
}

#[test]
fn reports_mistakes_when_building() {
    let closed = |on| Rule::new("bad", on, Effect::Closed);
    for (builder, expected) in [
        (Calendar::builder("x", "UTC"), "week is missing"),
        (
            office().hours("short", [Hours::new("open", at(12), at(9))]),
            "ends at or before its start",
        ),
        (
            office().hours(
                "split",
                [
                    Hours::new("open", at(9), at(12)),
                    Hours::new("open", at(11), at(17)),
                ],
            ),
            "overlap",
        ),
        (
            office().rule(Rule::new("bad", On::weekly(Friday), Effect::hours("late"))),
            "uses hours `late`",
        ),
        (
            office().rule(closed(On::relative("later", 1))),
            "not an earlier rule",
        ),
        (office().rule(closed(On::yearly(2, 30))), "never has"),
        (office().week(WORKDAYS), "cover every date once"),
        (office().main_spans(["regular"]), "not used by any hours"),
    ] {
        let message = builder.build().unwrap_err().to_string();
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn works_as_a_trait_object() {
    let calendar = office().build().unwrap();
    let schedule: &dyn Schedule = &calendar;
    assert!(schedule.is_open_on(date(2026, 1, 5)).unwrap());
    fn shareable<T: Clone + Send + Sync>(_: &T) {}
    shareable(&calendar);
}
