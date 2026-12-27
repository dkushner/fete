# fete

Calendars of open days and hours for Rust. A calendar can describe a stock
exchange, a library or a clinic, and can be built in code or loaded from YAML.

```rust
use fete::{Calendar, Effect, Hours, On, Rule, ScheduleExt};
use jiff::{SignedDuration, civil::{Weekday::*, date, time}};

let library = Calendar::builder("example.library", "America/Chicago")
    .covers(date(2025, 1, 1)..)
    .week([Tuesday, Wednesday, Thursday, Friday, Saturday])
    .hours("default", [Hours::new("open", time(10, 0, 0, 0), time(18, 0, 0, 0))])
    .rule(Rule::new("thanksgiving", On::nth(4, Thursday, 11), Effect::Closed))
    .build()
    .unwrap();

assert!(!library.is_open_on(date(2026, 11, 26)).unwrap());

let week = date(2026, 11, 23)..=date(2026, 11, 27);
let slots = library.slots(week, SignedDuration::from_mins(30)).unwrap();
assert_eq!(slots.count(), 48);
```

Turn on the `yaml` feature to use `Calendar::from_yaml`. See
[library.yaml](https://github.com/dkushner/fete/blob/master/crates/fete/tests/library.yaml) for a complete file.
