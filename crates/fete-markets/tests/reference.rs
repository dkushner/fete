use std::{collections::HashMap, fs, path::Path};

use fete::{Calendar, Day, Schedule};
use jiff::{
    ToSpan, ZonedDateTime,
    civil::{Date, date},
};

const LAST_REFERENCE_DAY: Date = date(2027, 12, 31);

struct Reference {
    single_days: HashMap<Date, String>,
    weekly: Vec<(Date, String)>,
}

impl Reference {
    fn read(id: &str) -> Self {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/reference")
            .join(format!("{id}.csv"));
        let csv = fs::read_to_string(path).unwrap_or_else(|_| panic!("{id} has no reference"));
        let mut reference = Self {
            single_days: HashMap::new(),
            weekly: Vec::new(),
        };
        for line in csv.lines().skip(2) {
            let [date, repeats, hours] = line
                .split(',')
                .collect::<Vec<_>>()
                .try_into()
                .expect("a row has three fields");
            let date = date.parse().unwrap();
            match repeats {
                "weekly" => reference.weekly.push((date, hours.to_owned())),
                _ => {
                    reference.single_days.insert(date, hours.to_owned());
                }
            }
        }
        reference
    }

    fn hours(&self, day: Date) -> &str {
        self.single_days
            .get(&day)
            .or_else(|| {
                let same_weekday =
                    |(from, _): &&(Date, String)| *from <= day && from.weekday() == day.weekday();
                self.weekly
                    .iter()
                    .rev()
                    .find(same_weekday)
                    .map(|(_, hours)| hours)
            })
            .map_or("closed", String::as_str)
    }
}

fn clock(day: Date, at: &ZonedDateTime) -> String {
    let offset = day.until(at.date()).unwrap().get_days();
    match offset {
        0 => at.strftime("%H:%M").to_string(),
        _ => format!("{offset}d{}", at.strftime("%H:%M")),
    }
}

fn hours(day: &Day) -> String {
    let mut spans: Vec<(&ZonedDateTime, &ZonedDateTime)> = Vec::new();
    for span in day.main_spans() {
        match spans.last_mut() {
            Some((_, end)) if *end == span.start() => *end = span.end(),
            _ => spans.push((span.start(), span.end())),
        }
    }
    if spans.is_empty() {
        return "closed".to_owned();
    }
    spans
        .iter()
        .map(|(start, end)| format!("{}/{}", clock(day.date(), start), clock(day.date(), end)))
        .collect::<Vec<_>>()
        .join(" ")
}

fn differences(calendar: &Calendar) -> Vec<String> {
    let reference = Reference::read(calendar.id());
    let (first, last) = calendar.covers();
    let last = last.map_or(LAST_REFERENCE_DAY, |last| last.min(LAST_REFERENCE_DAY));
    first
        .expect("every calendar has a first day")
        .series(1.day())
        .take_while(|day| *day <= last)
        .filter_map(|day| {
            let actual = hours(&calendar.day(day).unwrap());
            let expected = reference.hours(day);
            (actual != expected)
                .then(|| format!("{} {day}: {actual} instead of {expected}", calendar.id()))
        })
        .collect()
}

#[test]
fn every_calendar_matches_its_reference_on_every_day() {
    let calendars: Vec<Calendar> = fete_markets::all().collect();
    let differences: Vec<String> = std::thread::scope(|scope| {
        let checks: Vec<_> = calendars
            .iter()
            .map(|calendar| scope.spawn(|| differences(calendar)))
            .collect();
        checks
            .into_iter()
            .flat_map(|check| check.join().unwrap())
            .collect()
    });
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}
