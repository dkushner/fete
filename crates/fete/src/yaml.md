Loads a calendar from YAML.

This example uses most of the format. Put quotes around times.

```
use fete::{Calendar, Schedule};
use jiff::civil::date;

let pool = Calendar::from_yaml(r#"
fete: 1
id: example.pool
name: Harbour Pool
aliases: [pool]
time_zone: Australia/Sydney
covers: { from: 2026-01-01, through: 2027-12-31 }
main_spans: [public]

week:
  - { through: 2026-08-31, open: [mon, tue, wed, thu, fri, sat] }
  - { from: 2026-09-01, open: [mon, tue, wed, thu, fri, sat, sun] }

hours:
  default:
    - spans:
        - { kind: club, start: "05:30", end: "07:00" }
        - { kind: public, start: "07:00", end: "20:00" }
  short:
    - spans: [{ kind: public, start: "09:00", end: "13:00" }]

rules:
  - id: new-year
    name: New Year's Day
    date: { month: 1, day: 1 }
    observe: { sat: next_open, sun: next_open }
    effect: closed
  - id: good-friday
    date: { easter: western, days: -2 }
    effect: closed
  - id: easter-saturday
    date: { rule: good-friday, days: 1 }
    effect: { hours: short }
  - id: swim-lessons
    date: { weekday: wed }
    when: { from: 2026-02-01, except_years: [2027] }
    effect: { interrupt: { start: "10:00", end: "11:00" } }

exceptions:
  - { date: 2026-05-12, name: Pump repairs, effect: closed }
  - date: { from: 2026-07-06, through: 2026-07-10 }
    name: Gala week
    effect: { hours: short }
"#)?;

let repairs = pool.day(date(2026, 5, 12))?;
assert_eq!(repairs.reason(), Some("Pump repairs"));
# Ok::<(), Box<dyn std::error::Error>>(())
```

# Top Level

| Key | Meaning |
| --- | --- |
| `fete` | Format version, always `1`. Required. |
| `id` | Unique id. Required. |
| `name` | Display name. |
| `aliases` | Other names for the calendar. |
| `time_zone` | IANA time zone name. |
| `covers` | First and last dates as `from` and `through`. Either can be left out. |
| `main_spans` | Kinds of hours that count as open. All of them do by default. |
| `week` | Open weekdays, as `mon` to `sun`. |
| `hours` | Named sets of hours. Ordinary days use `default`. |
| `rules` | Changes that repeat, applied in order. |
| `exceptions` | One-off changes, applied after the rules. |
| `extends` | Id of the calendar to extend. Needs [`from_yaml_with`](Self::from_yaml_with). |
| `remove` | Ids of rules to drop from the extended calendar. |

A calendar that extends nothing also needs `time_zone`, `week` and
`hours`.

Entries in `week` and `hours` take `from` and `through` when they change over
time. Together they must cover every date once, in order.

# Hours

Each span has a `kind`, a `start` and an `end`. An end of `"24:00"` is the end
of the day. `opens` starts the span on an earlier day and can be `same_day`,
`day_before`, `previous_open_day` or `previous_week_day`. See
[`Opens`](crate::Opens).

# Rules

Each rule has an `id`, a `date` and an `effect`. The `name` is optional.

| `date` | Matches |
| --- | --- |
| `{ month: 12, day: 25 }` | The same date every year |
| `{ month: 11, weekday: thu, nth: 4 }` | The fourth Thursday of November |
| `{ month: 5, weekday: mon, nth: -1 }` | The last Monday of May |
| `{ weekday: wed }` | Every Wednesday |
| `{ dates: [2026-04-21, 2026-10-06] }` | Listed dates |
| `{ easter: western, days: -2 }` | Days from Easter, `western` or `orthodox` |
| `{ rule: good-friday, days: 1 }` | Days from an earlier rule |

`observe` moves the rule when its date falls on a given weekday. Each value is a
number of days, `next_open` or `previous_open`.

`when` limits the rule with `from`, `through`, `weekdays` and `except_years`.

# Exceptions

Each exception has a `date` and an `effect`. The `name` is optional. The date can
be one date, a list, or a range with `from` and `through`.

# Effects

| `effect` | Result |
| --- | --- |
| `closed` | Closes the day |
| `{ hours: short }` | Uses the named hours if the day is open |
| `{ open: short }` | Opens the day with the named hours |
| `{ interrupt: { start: "10:00", end: "11:00" } }` | Cuts a gap out of an open day |
| `none` | Changes nothing, but other rules can count from it |
