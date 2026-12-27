//! Exchange calendars for the `fete` crate.

use std::sync::LazyLock;

use fete::Calendar;

/// New York Stock Exchange and Nasdaq, from 1998.
pub fn new_york() -> Calendar {
    static CALENDAR: LazyLock<Calendar> = LazyLock::new(|| {
        Calendar::from_yaml(include_str!("../calendars/new-york.yaml"))
            .expect("bundled calendar is valid")
    });
    CALENDAR.clone()
}
