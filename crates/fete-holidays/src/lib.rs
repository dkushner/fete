//! Public holiday calendars for the `fete` crate.
//!
//! Each calendar is open all day from Monday to Friday, apart from public
//! holidays. Extend one to give a business its own week, hours and rules.
//!
//! ```
//! use fete::{Effect, Hours, On, Rule, ScheduleExt};
//! use jiff::civil::{Weekday::*, date, time};
//!
//! let shop = fete_holidays::united_states()
//!     .extend("corner-shop")
//!     .time_zone("America/Chicago")
//!     .week([Monday, Tuesday, Wednesday, Thursday, Friday, Saturday])
//!     .hours("default", [Hours::new("open", time(9, 0, 0, 0), time(18, 0, 0, 0))])
//!     .hours("short", [Hours::new("open", time(9, 0, 0, 0), time(13, 0, 0, 0))])
//!     .remove_rule("columbus")
//!     .rule(Rule::new("day-after", On::relative("thanksgiving", 1), Effect::Closed))
//!     .rule(Rule::new("christmas-eve", On::yearly(12, 24), Effect::hours("short")))
//!     .build()
//!     .unwrap();
//!
//! assert!(shop.is_open_on(date(2026, 10, 12)).unwrap());
//! assert!(!shop.is_open_on(date(2026, 11, 27)).unwrap());
//! ```
//!
//! In the United States, Canada and the United Kingdom, a holiday that falls on
//! a day off moves to a working day. The move follows the week of the calendar
//! that extends it. Independence Day 2026 is a Saturday, so an office closes on
//! Friday and the shop above closes on Saturday.
//!
//! ```
//! # use fete::ScheduleExt;
//! # use jiff::civil::{Weekday::*, date};
//! let office = fete_holidays::united_states();
//! assert!(!office.is_open_on(date(2026, 7, 3)).unwrap());
//!
//! let shop = office.extend("shop").week([Tuesday, Friday, Saturday]).build().unwrap();
//! assert!(shop.is_open_on(date(2026, 7, 3)).unwrap());
//! assert!(!shop.is_open_on(date(2026, 7, 4)).unwrap());
//! ```
//!
//! One-off holidays are rules too, so they can be removed by id. The page of each
//! calendar shows its definition, including rule ids. A calendar that extends
//! another lists only what differs.
//!
//! See the [`fete`] docs for the questions a calendar can answer.

#![warn(missing_docs)]

use std::sync::LazyLock;

use fete::Calendar;

macro_rules! calendars {
    ($($(#[$doc:meta])* $name:ident: $file:literal $(extends $parent:ident)?,)*) => {
        $(
            $(#[$doc])*
            ///
            /// # Definition
            ///
            /// ```yaml
            #[doc = include_str!(concat!("../calendars/", $file))]
            /// ```
            pub fn $name() -> Calendar {
                static CALENDAR: LazyLock<Calendar> = LazyLock::new(|| {
                    load(include_str!(concat!("../calendars/", $file)), &[$($parent)?])
                });
                CALENDAR.clone()
            }
        )*

        /// Every calendar in this crate.
        pub fn all() -> impl ExactSizeIterator<Item = Calendar> {
            const CALENDARS: &[fn() -> Calendar] = &[$($name),*];
            CALENDARS.iter().map(|calendar| calendar())
        }
    };
}

/// Finds a calendar by its id or its ISO 3166 code, such as `US` or `GB-SCT`.
pub fn find(name: &str) -> Option<Calendar> {
    all().find(|calendar| calendar.id() == name || calendar.aliases().iter().any(|a| a == name))
}

fn load(yaml: &str, parents: &[fn() -> Calendar]) -> Calendar {
    let find_parent = |id: &str| {
        parents
            .iter()
            .map(|parent| parent())
            .find(|parent| parent.id() == id)
    };
    Calendar::from_yaml_with(yaml, find_parent).expect("bundled calendar is valid")
}

calendars! {
    /// General holidays in the Canada Labour Code. Provinces differ.
    canada: "canada.yaml",

    /// Bank holidays in England and Wales.
    england_and_wales: "england-and-wales.yaml",

    /// Public holidays in France, without the two extra days in Alsace and Moselle.
    france: "france.yaml",

    /// Public holidays shared by every German state.
    germany: "germany.yaml",

    /// Public holidays in Ireland. A weekend holiday does not move.
    ireland: "ireland.yaml",

    /// Bank holidays in Northern Ireland.
    northern_ireland: "northern-ireland.yaml" extends england_and_wales,

    /// Bank holidays in Scotland. Local holidays differ.
    scotland: "scotland.yaml" extends england_and_wales,

    /// Federal holidays in the United States, without Inauguration Day.
    united_states: "united-states.yaml",
}
