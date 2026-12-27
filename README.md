# fete 🎉

[![License](https://img.shields.io/badge/license-MIT-blue.svg)](https://github.com/dkushner/fete/blob/master/LICENSE)
[![Crates.io](https://img.shields.io/crates/v/fete.svg)](https://crates.io/crates/fete)
[![Docs.rs](https://img.shields.io/docsrs/fete.svg)](https://docs.rs/fete)
[![Downloads](https://img.shields.io/crates/d/fete.svg)](https://crates.io/crates/fete)

Fete lets you define complex schedules and ask questions about them. You describe a weekly
pattern, the hours, and the days that break the pattern. Fete then tells you
which days are open, during which hours, and why.

It suits businesses, schools, stock exchanges and anything else that
keeps a schedule. Calendars can be written directly in Rust or loaded from YAML.

The [documentation](https://docs.rs/fete) explains the main ideas and covers every type.

## Install

Add fete from crates.io, along with
[jiff](https://docs.rs/jiff) for dates and times.

```sh
cargo add fete
cargo add jiff
```

## Examples

### Business Hours

This shop closes for lunch, keeps shorter hours on Saturday and takes two
holidays. When Christmas falls on a Sunday, it closes on the next open day.

Its bakery extends the shop's calendar, so it keeps the same week and holidays. Baking
for each day starts at 22:00 the night before.

```rust
use fete::{Calendar, Effect, Hours, Move, On, Opens, Rule, ScheduleExt};
use jiff::civil::{Weekday::*, date, time};

let shop = Calendar::builder("corner-shop", "Europe/Dublin")
    .week([Monday, Tuesday, Wednesday, Thursday, Friday, Saturday])
    .hours("default", [
        Hours::new("open", time(9, 0, 0, 0), time(13, 0, 0, 0)),
        Hours::new("open", time(14, 0, 0, 0), time(18, 0, 0, 0)),
    ])
    .hours("short", [Hours::new("open", time(10, 0, 0, 0), time(14, 0, 0, 0))])
    .rule(Rule::new("saturday", On::weekly(Saturday), Effect::hours("short")))
    .rule(Rule::new("new-year", On::yearly(1, 1), Effect::Closed))
    .rule(
        Rule::new("christmas", On::yearly(12, 25), Effect::Closed)
            .observe(Sunday, Move::NextOpen),
    )
    .build()
    .unwrap();

let lunchtime = date(2026, 6, 3).at(13, 30, 0, 0).in_tz("Europe/Dublin").unwrap();
assert!(!shop.is_open_at(lunchtime.timestamp()).unwrap());

let reopens = shop.next_open(lunchtime.timestamp()).unwrap();
assert_eq!(reopens.time(), time(14, 0, 0, 0));

assert_eq!(shop.next_open_day(date(2026, 12, 24)).unwrap(), date(2026, 12, 26));

let bakery = shop
    .extend("corner-shop-bakery")
    .remove_rule("saturday")
    .hours("default", [
        Hours::new("baking", time(22, 0, 0, 0), time(4, 0, 0, 0)).opens(Opens::DayBefore),
    ])
    .build()
    .unwrap();

let sunday_night = date(2026, 6, 7).at(23, 0, 0, 0).in_tz("Europe/Dublin").unwrap();
assert!(bakery.is_open_at(sunday_night.timestamp()).unwrap());
assert!(!bakery.is_open_on(date(2026, 12, 25)).unwrap());
```

`Opens::PreviousOpenDay` starts on the last open day instead, so Monday's baking would
start on Saturday night. `Opens::PreviousWeekDay` does the same but skips the night when
that day was a holiday.

### School Hours

A school year has a first and last day, early finishes and long breaks. Each
kind of time gets its own name, and `main_spans` picks the ones that count as
open. Here the after-school club is listed but does not count. Parent evenings follow no
pattern, so `On::dates` lists them.

```rust
use fete::{Calendar, Effect, Hours, On, Rule, Schedule, ScheduleExt};
use jiff::{ToSpan, civil::{Weekday::*, date, time}};

let winter_break = date(2026, 12, 21).series(1.day()).take(12);

let school = Calendar::builder("hillside-school", "America/Denver")
    .covers(date(2026, 8, 24)..=date(2027, 6, 4))
    .week([Monday, Tuesday, Wednesday, Thursday, Friday])
    .main_spans(["lessons"])
    .hours("default", [
        Hours::new("lessons", time(8, 30, 0, 0), time(15, 0, 0, 0)),
        Hours::new("club", time(15, 0, 0, 0), time(17, 0, 0, 0)),
    ])
    .hours("early-finish", [
        Hours::new("lessons", time(8, 30, 0, 0), time(13, 0, 0, 0)),
    ])
    .rule(Rule::new("wednesday", On::weekly(Wednesday), Effect::hours("early-finish")))
    .rule(Rule::new(
        "parent-evening",
        On::dates([date(2026, 10, 15), date(2027, 3, 11)]),
        Effect::hours("early-finish"),
    ))
    .rule(Rule::new("labor-day", On::nth(1, Monday, 9), Effect::Closed))
    .rule(Rule::new("thanksgiving", On::nth(4, Thursday, 11), Effect::Closed))
    .rule(Rule::new("day-after", On::relative("thanksgiving", 1), Effect::Closed))
    .except_named("Winter break", winter_break, Effect::Closed)
    .except_named("Snow day", [date(2027, 1, 13)], Effect::Closed)
    .build()
    .unwrap();

let snow_day = school.day(date(2027, 1, 13)).unwrap();
assert!(!snow_day.is_open());
assert_eq!(snow_day.reason(), Some("Snow day"));

let parent_evening = school.day(date(2026, 10, 15)).unwrap();
assert_eq!(parent_evening.main_spans().next().unwrap().end().time(), time(13, 0, 0, 0));

let december = school.open_days(date(2026, 12, 1)..date(2027, 1, 1)).unwrap();
assert_eq!(december.count(), 14);

assert!(school.day(date(2027, 7, 1)).is_err());
```

Dates outside `covers` return an error, so a missing school year never looks
like a closed one.

### Appointment Slots

`slots` cuts open time into equal lengths and skips everything else. A shorter
slot at the end of the day is kept unless you ask for `whole_only`.

```rust
use fete::{Calendar, Effect, Hours, ScheduleExt};
use jiff::{SignedDuration, civil::{Weekday::*, date, time}};

let staff_meeting = Effect::interrupt(time(10, 0, 0, 0), time(11, 0, 0, 0));

let clinic = Calendar::builder("clinic", "Asia/Tokyo")
    .week([Monday, Tuesday, Thursday])
    .hours("default", [Hours::new("open", time(9, 0, 0, 0), time(12, 30, 0, 0))])
    .except_named("Staff meeting", [date(2026, 5, 12)], staff_meeting)
    .build()
    .unwrap();

let week = date(2026, 5, 11)..=date(2026, 5, 15);
let slots = clinic.slots(week, SignedDuration::from_mins(60)).unwrap().whole_only();

let starts: Vec<String> = slots
    .map(|slot| slot.start.strftime("%a %H:%M").to_string())
    .collect();
assert_eq!(starts, [
    "Mon 09:00", "Mon 10:00", "Mon 11:00",
    "Tue 09:00", "Tue 11:00",
    "Thu 09:00", "Thu 10:00", "Thu 11:00",
]);
```

### YAML

Turn on the `yaml` feature to keep a calendar in a file. Put quotes around
times. The docs for
[`from_yaml`](https://docs.rs/fete/latest/fete/struct.Calendar.html#method.from_yaml) list
every key.

```sh
cargo add fete --features yaml
```

```yaml
fete: 1
id: example.library
name: Riverside Library
time_zone: America/Chicago

week:
  - open: [tue, wed, thu, fri, sat]

hours:
  default:
    - spans: [{ kind: open, start: "10:00", end: "18:00" }]
  late:
    - spans: [{ kind: open, start: "10:00", end: "21:00" }]

rules:
  - { id: late-thursday, date: { weekday: thu }, effect: { hours: late } }
  - { id: book-fair, date: { dates: [2026-04-21, 2026-10-06] }, effect: { hours: late } }
  - { id: thanksgiving, date: { month: 11, weekday: thu, nth: 4 }, effect: closed }

exceptions:
  - { date: 2026-06-09, name: Roof repairs, effect: closed }
  - { date: { from: 2026-08-03, through: 2026-08-07 }, name: Stocktake, effect: closed }
```

```rust,ignore
let library = Calendar::from_yaml(&std::fs::read_to_string("library.yaml")?)?;
```

Another file can extend this one. This branch has no late Thursdays and is cleaned
overnight. `opens` also takes `previous_open_day` and `previous_week_day`.

```yaml
fete: 1
extends: example.library
id: example.library.hillside
name: Hillside Library
main_spans: [open]
remove: [late-thursday]

hours:
  default:
    - spans:
        - { kind: cleaning, opens: day_before, start: "22:00", end: "02:00" }
        - { kind: open, start: "10:00", end: "18:00" }
```

`from_yaml_with` asks you for the calendar named in `extends`.

```rust,ignore
let hillside = Calendar::from_yaml_with(&std::fs::read_to_string("hillside.yaml")?, |id| {
    (id == library.id()).then(|| library.clone())
})?;
```

## How a Day Is Decided

1. The weekly pattern says whether the day is open.
2. Rules apply in the order they were added. A day closed by a rule stays closed.
3. Exceptions apply last and override rules.

## Ready-Made Calendars

### Public Holidays

The `fete-holidays` crate holds public holidays for Canada, France, Germany, Ireland, the United
States and the parts of the United Kingdom. Extend one to start a business calendar.

```rust,ignore
let shop = fete_holidays::united_states()
    .extend("corner-shop")
    .time_zone("America/Chicago")
    .week([Monday, Tuesday, Wednesday, Thursday, Friday, Saturday])
    .hours("default", [Hours::new("open", time(9, 0, 0, 0), time(18, 0, 0, 0))])
    .remove_rule("columbus")
    .rule(Rule::new("day-after", On::relative("thanksgiving", 1), Effect::Closed))
    .build()?;
```

Holidays that move off a weekend follow the new calendar's week. Independence Day 2026 is a
Saturday, so an office closes on Friday but this shop closes on Saturday.

### Markets

The `fete-markets` crate holds more than 100 calendars for stock, futures and bond
markets. Each one has a function, and `find` looks them up by id or by a common name such
as a MIC.

```rust,ignore
use fete::ScheduleExt;

let new_york = fete_markets::new_york();
let london = fete_markets::find("XLON").unwrap();
let next = london.next_open_day(date(2026, 12, 24))?;
```

Most start in 2000. Markets that announce their holidays year by year end where the known dates
end, usually in 2027.

## License

MIT
