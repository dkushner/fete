use std::collections::BTreeMap;

use jiff::civil::{Date, Time, Weekday};
use serde::{Deserialize, Deserializer, de::Error};

use crate::{
    DefinitionError, Easter, Effect, Hours, Move, On, Rule,
    definition::{Definition, Exception},
    period::{Dated, Period},
};

const FORMAT_VERSION: u32 = 1;

pub(crate) fn parse(yaml: &str) -> Result<Definition, DefinitionError> {
    let file: File =
        yaml_serde::from_str(yaml).map_err(|error| DefinitionError::new(error.to_string()))?;
    file.try_into()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    fete: u32,
    id: String,
    name: Option<String>,
    #[serde(default)]
    aliases: Vec<String>,
    time_zone: String,
    #[serde(default)]
    covers: DateRange,
    #[serde(default)]
    main_spans: Vec<String>,
    week: Vec<Week>,
    hours: BTreeMap<String, Vec<HoursPeriod>>,
    #[serde(default)]
    rules: Vec<RuleEntry>,
    #[serde(default)]
    exceptions: Vec<ExceptionEntry>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct DateRange {
    from: Option<Date>,
    through: Option<Date>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Week {
    from: Option<Date>,
    through: Option<Date>,
    open: Vec<DayName>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoursPeriod {
    from: Option<Date>,
    through: Option<Date>,
    spans: Vec<SpanEntry>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SpanEntry {
    kind: String,
    start: ClockTime,
    end: ClockTime,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleEntry {
    id: String,
    name: Option<String>,
    date: Occurrence,
    #[serde(default)]
    observe: BTreeMap<DayName, MoveEntry>,
    #[serde(default)]
    when: When,
    effect: EffectEntry,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Occurrence {
    month: Option<i8>,
    day: Option<i8>,
    weekday: Option<DayName>,
    nth: Option<i8>,
    easter: Option<EasterEntry>,
    rule: Option<String>,
    days: Option<i16>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum EasterEntry {
    Western,
    Orthodox,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct When {
    from: Option<Date>,
    through: Option<Date>,
    weekdays: Option<Vec<DayName>>,
    #[serde(default)]
    except_years: Vec<i16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExceptionEntry {
    date: ExceptionDates,
    name: Option<String>,
    effect: EffectEntry,
}

#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "expected a date, a list of dates, or a range with `from` and `through`"
)]
enum ExceptionDates {
    One(Date),
    Many(Vec<Date>),
    Range { from: Date, through: Date },
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
enum DayName {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "expected a number of days, `next_open` or `previous_open`"
)]
enum MoveEntry {
    Days(i16),
    Search(SearchMove),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum SearchMove {
    NextOpen,
    PreviousOpen,
}

#[derive(Deserialize)]
#[serde(
    untagged,
    expecting = "expected `closed`, `none`, `open`, `hours` or `interrupt`"
)]
enum EffectEntry {
    Word(EffectWord),
    Open(OpenEntry),
    Hours(HoursEntry),
    Interrupt(InterruptEntry),
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum EffectWord {
    Closed,
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenEntry {
    open: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HoursEntry {
    hours: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InterruptEntry {
    interrupt: Interruption,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Interruption {
    start: ClockTime,
    end: ClockTime,
}

struct ClockTime(Time);

impl<'de> Deserialize<'de> for ClockTime {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let expected = || D::Error::custom("expected a quoted time such as \"09:30\"");
        let text = String::deserialize(deserializer).map_err(|_| expected())?;
        if text == "24:00" {
            return Ok(Self(Time::midnight()));
        }
        Time::strptime("%H:%M", &text)
            .map(Self)
            .map_err(|_| expected())
    }
}

impl TryFrom<File> for Definition {
    type Error = DefinitionError;

    fn try_from(file: File) -> Result<Self, DefinitionError> {
        if file.fete != FORMAT_VERSION {
            return Err(DefinitionError::new(format!(
                "format version {} is not supported",
                file.fete
            )));
        }
        Ok(Self {
            id: file.id,
            name: file.name,
            aliases: file.aliases,
            time_zone: file.time_zone,
            covers: period(file.covers.from, file.covers.through),
            main_spans: file.main_spans,
            week: file
                .week
                .into_iter()
                .map(|week| Dated {
                    period: period(week.from, week.through),
                    value: weekdays(week.open),
                })
                .collect(),
            hours: file
                .hours
                .into_iter()
                .map(|(name, periods)| (name, periods.into_iter().map(Into::into).collect()))
                .collect(),
            rules: file
                .rules
                .into_iter()
                .map(TryInto::try_into)
                .collect::<Result<_, _>>()?,
            exceptions: file.exceptions.into_iter().map(Into::into).collect(),
        })
    }
}

impl From<HoursPeriod> for Dated<Vec<Hours>> {
    fn from(entry: HoursPeriod) -> Self {
        Self {
            period: period(entry.from, entry.through),
            value: entry
                .spans
                .into_iter()
                .map(|span| Hours::new(&span.kind, span.start.0, span.end.0))
                .collect(),
        }
    }
}

impl TryFrom<RuleEntry> for Rule {
    type Error = DefinitionError;

    fn try_from(entry: RuleEntry) -> Result<Self, DefinitionError> {
        let on = entry.date.into_on(&entry.id)?;
        let mut rule = Self::new(entry.id, on, entry.effect.into());
        rule.name = entry.name;
        rule.period = period(entry.when.from, entry.when.through);
        rule.weekdays = entry.when.weekdays.map(weekdays);
        rule.except_years = entry.when.except_years;
        for (weekday, to) in entry.observe {
            rule = rule.observe(weekday.into(), to.into());
        }
        Ok(rule)
    }
}

impl Occurrence {
    fn into_on(self, id: &str) -> Result<On, DefinitionError> {
        match self {
            Self {
                month: Some(month),
                day: Some(day),
                weekday: None,
                nth: None,
                easter: None,
                rule: None,
                days: None,
            } => Ok(On::yearly(month, day)),
            Self {
                month: Some(month),
                weekday: Some(weekday),
                nth: Some(nth),
                day: None,
                easter: None,
                rule: None,
                days: None,
            } => Ok(On::nth(nth, weekday.into(), month)),
            Self {
                weekday: Some(weekday),
                month: None,
                day: None,
                nth: None,
                easter: None,
                rule: None,
                days: None,
            } => Ok(On::weekly(weekday.into())),
            Self {
                easter: Some(kind),
                days,
                month: None,
                day: None,
                weekday: None,
                nth: None,
                rule: None,
            } => Ok(On::easter(kind.into(), days.unwrap_or(0))),
            Self {
                rule: Some(rule),
                days: Some(days),
                month: None,
                day: None,
                weekday: None,
                nth: None,
                easter: None,
            } => Ok(On::relative(rule, days)),
            _ => Err(DefinitionError::new(format!(
                "rule `{id}` has an unknown combination of `date` keys"
            ))),
        }
    }
}

impl From<ExceptionEntry> for Exception {
    fn from(entry: ExceptionEntry) -> Self {
        Self {
            dates: entry.date.into(),
            name: entry.name,
            effect: entry.effect.into(),
        }
    }
}

impl From<ExceptionDates> for Vec<Date> {
    fn from(dates: ExceptionDates) -> Self {
        match dates {
            ExceptionDates::One(date) => vec![date],
            ExceptionDates::Many(dates) => dates,
            ExceptionDates::Range { from, through } => from
                .series(jiff::Span::new().days(1))
                .take_while(|date| *date <= through)
                .collect(),
        }
    }
}

impl From<EffectEntry> for Effect {
    fn from(entry: EffectEntry) -> Self {
        match entry {
            EffectEntry::Word(EffectWord::Closed) => Self::Closed,
            EffectEntry::Word(EffectWord::None) => Self::Nothing,
            EffectEntry::Open(entry) => Self::Open(entry.open),
            EffectEntry::Hours(entry) => Self::Hours(entry.hours),
            EffectEntry::Interrupt(entry) => Self::Interrupt {
                start: entry.interrupt.start.0,
                end: entry.interrupt.end.0,
            },
        }
    }
}

impl From<MoveEntry> for Move {
    fn from(entry: MoveEntry) -> Self {
        match entry {
            MoveEntry::Days(days) => Self::Days(days),
            MoveEntry::Search(SearchMove::NextOpen) => Self::NextOpen,
            MoveEntry::Search(SearchMove::PreviousOpen) => Self::PreviousOpen,
        }
    }
}

impl From<EasterEntry> for Easter {
    fn from(entry: EasterEntry) -> Self {
        match entry {
            EasterEntry::Western => Self::Western,
            EasterEntry::Orthodox => Self::Orthodox,
        }
    }
}

impl From<DayName> for Weekday {
    fn from(name: DayName) -> Self {
        match name {
            DayName::Mon => Self::Monday,
            DayName::Tue => Self::Tuesday,
            DayName::Wed => Self::Wednesday,
            DayName::Thu => Self::Thursday,
            DayName::Fri => Self::Friday,
            DayName::Sat => Self::Saturday,
            DayName::Sun => Self::Sunday,
        }
    }
}

fn period(first: Option<Date>, last: Option<Date>) -> Period {
    Period { first, last }
}

fn weekdays(names: Vec<DayName>) -> Vec<Weekday> {
    names.into_iter().map(Into::into).collect()
}
