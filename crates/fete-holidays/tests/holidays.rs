use std::collections::HashSet;

use fete::{Calendar, Schedule, ScheduleExt};
use jiff::civil::{Date, Weekday::*, date};

fn closed(calendar: &Calendar, dates: impl IntoIterator<Item = Date>) -> bool {
    dates
        .into_iter()
        .all(|date| !calendar.is_open_on(date).unwrap())
}

fn open_on_saturdays(calendar: Calendar) -> Calendar {
    calendar
        .extend("shop")
        .week([Monday, Tuesday, Wednesday, Thursday, Friday, Saturday])
        .build()
        .unwrap()
}

#[test]
fn ids_and_codes_are_unique_and_can_be_found() {
    let mut seen = HashSet::new();
    for calendar in fete_holidays::all() {
        let names = calendar.aliases().iter().map(String::as_str);
        for name in names.chain([calendar.id()]) {
            assert!(seen.insert(name.to_owned()), "{name} is used twice");
            assert_eq!(fete_holidays::find(name).unwrap().id(), calendar.id());
        }
    }
    assert!(fete_holidays::find("nowhere").is_none());
}

#[test]
fn a_saturday_holiday_only_moves_when_saturday_is_a_day_off() {
    let office = fete_holidays::united_states();
    let shop = open_on_saturdays(office.clone());
    let (friday, saturday) = (date(2026, 7, 3), date(2026, 7, 4));

    assert_eq!(
        office.day(friday).unwrap().reason(),
        Some("Independence Day")
    );
    assert!(shop.is_open_on(friday).unwrap());
    assert_eq!(
        shop.day(saturday).unwrap().reason(),
        Some("Independence Day")
    );
}

#[test]
fn a_sunday_holiday_still_moves_to_monday_for_a_shop() {
    let shop = open_on_saturdays(fete_holidays::united_states());
    assert!(closed(&shop, [date(2027, 7, 5)]));
}

#[test]
fn christmas_and_boxing_day_never_share_a_day() {
    let office = fete_holidays::england_and_wales();
    assert!(closed(&office, [date(2021, 12, 27), date(2021, 12, 28)]));
    assert!(closed(&office, [date(2022, 12, 26), date(2022, 12, 27)]));

    let shop = open_on_saturdays(office);
    assert!(closed(&shop, [date(2021, 12, 25), date(2021, 12, 27)]));
    assert!(shop.is_open_on(date(2021, 12, 28)).unwrap());
}

#[test]
fn moved_and_extra_bank_holidays_before_the_reference_data() {
    let extra = [
        date(2002, 6, 3),
        date(2002, 6, 4),
        date(2011, 4, 29),
        date(2012, 6, 4),
        date(2012, 6, 5),
        date(2020, 5, 8),
    ];
    let usual = [date(2002, 5, 27), date(2012, 5, 28), date(2020, 5, 4)];
    for calendar in [
        fete_holidays::england_and_wales(),
        fete_holidays::scotland(),
        fete_holidays::northern_ireland(),
    ] {
        assert!(closed(&calendar, extra), "{}", calendar.id());
        for date in usual {
            assert!(
                calendar.is_open_on(date).unwrap(),
                "{} {date}",
                calendar.id()
            );
        }
    }
}

#[test]
fn a_one_off_holiday_can_be_removed() {
    let shop = fete_holidays::scotland()
        .extend("shop")
        .remove_rule("world-cup")
        .build()
        .unwrap();
    assert!(shop.is_open_on(date(2026, 6, 15)).unwrap());
}
