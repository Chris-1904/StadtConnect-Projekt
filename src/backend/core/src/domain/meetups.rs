use chrono::{DateTime, Datelike, NaiveDate, TimeZone, Utc};
use chrono_tz::Europe::Berlin;
use uuid::Uuid;

pub mod creation;
pub const KINDS: &[&str] = &["sport", "study"];
pub const CATEGORIES: &[&str] = &[
    "BMX-Anlagen",
    "Basketballplätze",
    "Bibliotheken",
    "Calisthenics-Anlagen",
    "Fußballplätze / Bolzplätze",
    "Laufbahnen",
    "Skateparks",
    "Tischtennisplatten",
];
pub const DISTRICTS: &[&str] = &["Lindenhof", "Neckarau", "Rheinau"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MeetupKey {
    pub starts_at: DateTime<Utc>,
    pub id: Uuid,
}

pub struct MeetupPlace {
    pub id: String,
    pub name: String,
    pub district: String,
}

pub struct MeetupSummary {
    pub key: MeetupKey,
    pub kind: String,
    pub category: String,
    pub title: String,
    pub place: MeetupPlace,
    pub ends_at: Option<DateTime<Utc>>,
    pub max_participants: i16,
    pub participant_count: i64,
}

impl MeetupSummary {
    pub fn available_places(&self) -> i16 {
        // An überbuchten Bestandsdaten sind ebenfalls keine Plätze frei.
        (i64::from(self.max_participants) - self.participant_count).max(0) as i16
    }
}

pub struct MeetupDetail {
    pub summary: MeetupSummary,
    pub description: Option<String>,
    pub meeting_point: String,
    pub host_display_name: String,
    pub level: Option<String>,
    pub topic: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DayWindow {
    pub start: DateTime<Utc>,
    pub end: DateTime<Utc>,
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    let date = NaiveDate::parse_from_str(value, "%Y-%m-%d").ok()?;
    ((1..=9999).contains(&date.year()) && date.format("%Y-%m-%d").to_string() == value)
        .then_some(date)
}

pub(crate) fn date_filter(
    now: DateTime<Utc>,
    date: Option<&str>,
    today: bool,
) -> Result<Option<DayWindow>, InvalidDate> {
    let date = date
        .map(|value| parse_date(value).ok_or(InvalidDate))
        .transpose()?;
    let berlin_today = now.with_timezone(&Berlin).date_naive();
    if today && date.is_some_and(|date| date != berlin_today) {
        return Err(InvalidDate);
    }
    let Some(date) = date.or(today.then_some(berlin_today)) else {
        return Ok(None);
    };
    let midnight = |day: NaiveDate| {
        Berlin
            .from_local_datetime(&day.and_hms_opt(0, 0, 0).ok_or(InvalidDate)?)
            .single()
            .map(|instant| instant.to_utc())
            .ok_or(InvalidDate)
    };
    Ok(Some(DayWindow {
        start: midnight(date)?,
        end: midnight(date.succ_opt().ok_or(InvalidDate)?)?,
    }))
}

#[derive(Debug, PartialEq, Eq)]
pub struct InvalidDate;
