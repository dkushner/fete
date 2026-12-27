use jiff::{ToSpan, civil::Date};

use crate::definition::Easter;

pub(crate) fn easter_sunday(kind: Easter, year: i16) -> Option<Date> {
    match kind {
        Easter::Western => western(year),
        Easter::Orthodox => orthodox(year),
    }
}

// Anonymous Gregorian algorithm
fn western(year: i16) -> Option<Date> {
    let year = i32::from(year);
    let golden = year.rem_euclid(19);
    let century = year.div_euclid(100);
    let year_of_century = year.rem_euclid(100);
    let correction = (century - (century + 8).div_euclid(25) + 1).div_euclid(3);
    let epact = (19 * golden + century - century.div_euclid(4) - correction + 15).rem_euclid(30);
    let weekday = (32 + 2 * century.rem_euclid(4) + 2 * year_of_century.div_euclid(4)
        - epact
        - year_of_century.rem_euclid(4))
    .rem_euclid(7);
    let late = (golden + 11 * epact + 22 * weekday).div_euclid(451);
    date_from_march(year, epact + weekday - 7 * late + 22)
}

// Meeus Julian algorithm, converted to the Gregorian calendar
fn orthodox(year: i16) -> Option<Date> {
    let year = i32::from(year);
    let epact = (19 * year.rem_euclid(19) + 15).rem_euclid(30);
    let weekday = (2 * year.rem_euclid(4) + 4 * year.rem_euclid(7) - epact + 34).rem_euclid(7);
    let julian_offset = year.div_euclid(100) - year.div_euclid(400) - 2;
    date_from_march(year, epact + weekday + 22 + julian_offset)
}

fn date_from_march(year: i32, day: i32) -> Option<Date> {
    Date::new(i16::try_from(year).ok()?, 3, 1)
        .ok()?
        .checked_add((day - 1).days())
        .ok()
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn western_dates() {
        for expected in [
            date(1961, 4, 2),
            date(2000, 4, 23),
            date(2008, 3, 23),
            date(2024, 3, 31),
            date(2026, 4, 5),
            date(2038, 4, 25),
        ] {
            assert_eq!(western(expected.year()), Some(expected));
        }
    }

    #[test]
    fn orthodox_dates() {
        for expected in [
            date(2000, 4, 30),
            date(2021, 5, 2),
            date(2024, 5, 5),
            date(2025, 4, 20),
            date(2026, 4, 12),
        ] {
            assert_eq!(orthodox(expected.year()), Some(expected));
        }
    }
}
