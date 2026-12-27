//! Calendars of open days and hours, built in Rust or loaded from YAML.
//!
//! A [`Calendar`] holds a weekly pattern, the hours of an open day and the days
//! that break the pattern. The methods of [`ScheduleExt`] answer questions about
//! it. Dates and times come from [`jiff`](https://docs.rs/jiff).
//!
//! # Getting started
//!
//! ```sh
//! cargo add fete jiff
//! ```
//!
//! This museum opens from Tuesday to Sunday, stays open late on Fridays and
//! closes on Christmas Day.
//!
//! ```
//! use fete::{Calendar, Effect, Hours, On, Rule, ScheduleExt};
//! use jiff::civil::{Weekday::*, date, time};
//!
//! let museum = Calendar::builder("museum", "Europe/Madrid")
//!     .week([Tuesday, Wednesday, Thursday, Friday, Saturday, Sunday])
//!     .hours("default", [Hours::new("open", time(10, 0, 0, 0), time(18, 0, 0, 0))])
//!     .hours("late", [Hours::new("open", time(10, 0, 0, 0), time(21, 0, 0, 0))])
//!     .rule(Rule::new("late-friday", On::weekly(Friday), Effect::hours("late")))
//!     .rule(Rule::new("christmas", On::yearly(12, 25), Effect::Closed))
//!     .build()?;
//!
//! assert!(!museum.is_open_on(date(2026, 12, 25))?);
//! assert_eq!(museum.next_open_day(date(2026, 12, 24))?, date(2026, 12, 26));
//!
//! let friday_evening = date(2026, 6, 5).at(20, 0, 0, 0).in_tz("Europe/Madrid")?;
//! assert!(museum.is_open_at(friday_evening.timestamp())?);
//!
//! let closes = museum.next_close(friday_evening.timestamp())?;
//! assert_eq!(closes.time(), time(21, 0, 0, 0));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Asking questions
//!
//! Bring [`ScheduleExt`] into scope to use these methods.
//!
//! | Question | Method |
//! | --- | --- |
//! | Is this day open? | [`is_open_on`](ScheduleExt::is_open_on) |
//! | Is it open at this moment? | [`is_open_at`](ScheduleExt::is_open_at) |
//! | Which day opens next, or opened last? | [`next_open_day`](ScheduleExt::next_open_day), [`previous_open_day`](ScheduleExt::previous_open_day) |
//! | When does it next open or close? | [`next_open`](ScheduleExt::next_open), [`next_close`](ScheduleExt::next_close) |
//! | Which days are open in this range? | [`open_days`](ScheduleExt::open_days) |
//! | How does the open time divide into appointments? | [`slots`](ScheduleExt::slots) |
//! | What are the hours of this day, and why? | [`Schedule::day`] |
//!
//! # Sets of hours
//!
//! Each call to [`Builder::hours`] adds a named set. Open days use the set named
//! `default`, which every calendar needs. Any other set, such as `late` above, is
//! only used on days when a rule or exception asks for it with [`Effect::hours`]
//! or [`Effect::open`].
//!
//! # Kinds of time
//!
//! The first argument of [`Hours::new`] is the kind, a label of your choice. It
//! tells apart the different parts of a day. Every kind counts as open unless
//! [`Builder::main_spans`] lists the ones that do.
//!
//! Here the gym has staffed and unstaffed hours, and only staffed time counts as
//! open. [`Day::spans`] still returns both, while [`Day::main_spans`] returns the
//! staffed ones.
//!
//! ```
//! use fete::{Calendar, Hours, Schedule, ScheduleExt};
//! use jiff::civil::{Weekday::*, date, time};
//!
//! let gym = Calendar::builder("gym", "America/Toronto")
//!     .week([Monday, Tuesday, Wednesday, Thursday, Friday])
//!     .hours("default", [
//!         Hours::new("unstaffed", time(5, 0, 0, 0), time(9, 0, 0, 0)),
//!         Hours::new("staffed", time(9, 0, 0, 0), time(17, 0, 0, 0)),
//!     ])
//!     .main_spans(["staffed"])
//!     .build()?;
//!
//! let monday = gym.day(date(2026, 6, 1))?;
//! assert_eq!(monday.spans().len(), 2);
//! assert_eq!(monday.main_spans().count(), 1);
//!
//! let early = date(2026, 6, 1).at(6, 0, 0, 0).in_tz("America/Toronto")?;
//! assert!(!gym.is_open_at(early.timestamp())?);
//! assert!(monday.spans()[0].contains(early.timestamp()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # How a day is decided
//!
//! 1. The weekly pattern says whether the day is open.
//! 2. Rules apply in the order they were added. A day closed by a rule stays
//!    closed.
//! 3. Exceptions apply last and override rules.
//!
//! Use a [`Rule`] for something that repeats and [`Builder::except`] for a one-off
//! change. [`Day::reason`] names the rule or exception that decided the day.
//!
//! # Errors
//!
//! [`Builder::build`] returns a [`DefinitionError`] when the parts of a calendar do
//! not fit together. Queries return a [`LookupError`] in these cases.
//!
//! - The answer needs a date outside [`Builder::covers`].
//! - A search finds nothing within ten years, such as the next opening of a
//!   calendar that is always closed.
//! - The slot length is zero or negative.
//!
//! # Extending a calendar
//!
//! [`Calendar::extend`] starts a new calendar from an existing one. Two companion
//! crates have calendars to start from.
//!
//! - [`fete-holidays`](https://docs.rs/fete-holidays) has public holidays.
//! - [`fete-markets`](https://docs.rs/fete-markets) has stock, futures and bond
//!   markets.
//!
//! # Features
//!
//! - `yaml` loads calendars from YAML. It is off by default. See
//!   [`Calendar::from_yaml`](https://docs.rs/fete/latest/fete/struct.Calendar.html#method.from_yaml)
//!   for the format.
//!
//! The [README](https://github.com/dkushner/fete#readme) has longer examples for a
//! shop, a school and a clinic.

#![cfg_attr(docsrs, feature(doc_cfg))]
#![warn(missing_docs)]

mod builder;
mod calendar;
mod definition;
mod easter;
mod error;
mod period;
mod resolve;
mod schedule;
mod slots;
mod validate;
#[cfg(feature = "yaml")]
mod yaml;

pub use builder::Builder;
pub use calendar::Calendar;
pub use definition::{Easter, Effect, Hours, Move, On, Opens, Rule};
pub use error::{DefinitionError, LookupError};
pub use schedule::{Day, Days, Schedule, ScheduleExt, Span};
pub use slots::{Slot, Slots};

#[cfg(doctest)]
#[doc = include_str!("../../../README.md")]
struct Readme;
