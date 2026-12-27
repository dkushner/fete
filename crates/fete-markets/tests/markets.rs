use std::collections::HashMap;

use fete::{Schedule, ScheduleExt};
use jiff::{Timestamp, civil::date};

fn at(text: &str) -> Timestamp {
    text.parse().unwrap()
}

#[test]
fn ids_and_aliases_are_unique() {
    let mut owners = HashMap::new();
    for calendar in fete_markets::all() {
        let names = calendar.aliases().iter().map(String::as_str);
        for name in names.chain([calendar.id()]) {
            let other = owners.insert(name.to_owned(), calendar.id().to_owned());
            assert_eq!(other, None, "{name} is also used by {}", calendar.id());
        }
    }
}

#[test]
fn finds_calendars_by_id_and_alias() {
    for name in ["uk.lse", "LSE", "XLON"] {
        assert_eq!(fete_markets::find(name).unwrap().id(), "uk.lse");
    }
    assert!(fete_markets::find("nowhere").is_none());
}

#[test]
fn night_trading_belongs_to_the_next_trading_day() {
    let gold = fete_markets::shanghai_precious_metals();
    let monday = gold.day(date(2026, 3, 16)).unwrap();
    let night = &monday.spans()[0];
    assert_eq!(night.kind(), "night");
    assert_eq!(night.start().timestamp(), at("2026-03-13T21:00:00+08:00"));
    assert_eq!(night.end().timestamp(), at("2026-03-14T02:30:00+08:00"));

    assert!(gold.is_open_at(at("2026-03-14T01:00:00+08:00")).unwrap());
    assert!(!gold.is_open_at(at("2026-03-14T03:00:00+08:00")).unwrap());
}

#[test]
fn no_night_trading_before_a_holiday() {
    let gold = fete_markets::shanghai_precious_metals();
    assert!(!gold.is_open_at(at("2026-04-30T21:30:00+08:00")).unwrap());
    let reopening = gold.day(date(2026, 5, 6)).unwrap();
    assert!(
        reopening
            .spans()
            .iter()
            .all(|span| span.kind() == "regular")
    );
}

#[test]
fn overnight_trading_in_new_york_is_not_part_of_the_main_session() {
    let arca = fete_markets::nyse_arca();
    let day = arca.day(date(2026, 12, 7)).unwrap();
    let kinds: Vec<&str> = day.spans().iter().map(|span| span.kind()).collect();
    assert_eq!(kinds, ["night", "pre", "regular", "post"]);
    assert_eq!(day.main_spans().count(), 1);
}

#[test]
fn futures_reopen_on_sunday_evening() {
    let futures = fete_markets::us_futures();
    let friday_night = at("2026-03-13T19:00:00-04:00");
    let reopens = futures.next_open(friday_night).unwrap();
    assert_eq!(reopens.timestamp(), at("2026-03-15T18:00:00-04:00"));
}

#[test]
fn always_open_never_closes() {
    let calendar = fete_markets::always_open();
    let now = at("2026-12-26T12:00:00Z");
    assert!(calendar.is_open_at(now).unwrap());
    assert!(calendar.next_close(now).is_err());
}

#[test]
fn listed_calendars_stop_where_their_dates_stop() {
    let singapore = fete_markets::singapore();
    assert!(singapore.day(date(2026, 12, 31)).is_ok());
    assert!(singapore.day(date(2027, 1, 1)).is_err());
}
