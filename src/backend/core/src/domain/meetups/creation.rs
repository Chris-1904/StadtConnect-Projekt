use chrono::{DateTime, NaiveDateTime, Utc};

use super::{CATEGORIES, KINDS};

pub struct MeetupCreationInput {
    pub kind: String,
    pub category: String,
    pub title: String,
    pub description: Option<String>,
    pub place_id: String,
    pub starts_at: String,
    pub ends_at: Option<String>,
    pub meeting_point: String,
    pub max_participants: i64,
    pub level: Option<String>,
    pub topic: Option<String>,
}

#[derive(Debug)]
pub struct NewMeetup {
    pub kind: String,
    pub category: String,
    pub title: String,
    pub description: Option<String>,
    pub place_id: String,
    pub starts_at: DateTime<Utc>,
    pub ends_at: Option<DateTime<Utc>>,
    pub meeting_point: String,
    pub max_participants: i16,
    pub level: Option<String>,
    pub topic: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CreationFieldError {
    Required(&'static str),
    Format(&'static str),
    Range(&'static str),
    Unexpected(&'static str),
    PlaceNotFound,
    CategoryMismatch,
    StartNotInFuture,
    EndNotAfterStart,
}

impl TryFrom<MeetupCreationInput> for NewMeetup {
    type Error = CreationFieldError;

    fn try_from(input: MeetupCreationInput) -> Result<Self, Self::Error> {
        use CreationFieldError::*;

        if !KINDS.contains(&input.kind.as_str()) {
            return Err(Format("/kind"));
        }
        let study = input.kind == "study";
        if !CATEGORIES.contains(&input.category.as_str()) {
            return Err(Format("/category"));
        }
        if study != (input.category == "Bibliotheken") {
            return Err(CategoryMismatch);
        }
        let (level, topic) = if study {
            if input.level.is_some() {
                return Err(Unexpected("/level"));
            }
            let topic = input.topic.ok_or(Required("/topic"))?;
            (None, Some(trimmed(topic, "/topic", 100)?))
        } else {
            if input.topic.is_some() {
                return Err(Unexpected("/topic"));
            }
            let level = input.level.unwrap_or_else(|| "all".into());
            if !["all", "beginner", "advanced"].contains(&level.as_str()) {
                return Err(Format("/level"));
            }
            (Some(level), None)
        };
        let title = trimmed(input.title, "/title", 90)?;
        let meeting_point = trimmed(input.meeting_point, "/meetingPoint", 180)?;
        let description = input
            .description
            .map(|value| trimmed(value, "/description", 800))
            .transpose()?;
        check_text(&input.place_id, "/placeId", 128)?;
        if !(2..=50).contains(&input.max_participants) {
            return Err(Range("/maxParticipants"));
        }
        let starts_at = utc_instant(&input.starts_at, "/startsAt")?;
        let ends_at = input
            .ends_at
            .as_deref()
            .map(|value| utc_instant(value, "/endsAt"))
            .transpose()?;
        if ends_at.is_some_and(|end| end <= starts_at) {
            return Err(EndNotAfterStart);
        }

        Ok(Self {
            kind: input.kind,
            category: input.category,
            title,
            description,
            place_id: input.place_id,
            starts_at,
            ends_at,
            meeting_point,
            max_participants: input.max_participants as i16,
            level,
            topic,
        })
    }
}

impl NewMeetup {
    pub fn check_place(&self, categories: Option<&[String]>) -> Result<(), CreationFieldError> {
        let categories = categories.ok_or(CreationFieldError::PlaceNotFound)?;
        if !categories.contains(&self.category) {
            return Err(CreationFieldError::CategoryMismatch);
        }
        Ok(())
    }

    pub fn check_start(&self, now: DateTime<Utc>) -> Result<(), CreationFieldError> {
        if self.starts_at <= now {
            return Err(CreationFieldError::StartNotInFuture);
        }
        Ok(())
    }
}

fn trimmed(value: String, field: &'static str, max: usize) -> Result<String, CreationFieldError> {
    let value = value.trim();
    check_text(value, field, max)?;
    Ok(value.to_owned())
}

fn check_text(value: &str, field: &'static str, max: usize) -> Result<(), CreationFieldError> {
    if value.is_empty() {
        return Err(CreationFieldError::Required(field));
    }
    if value.chars().count() > max {
        return Err(CreationFieldError::Range(field));
    }
    if value.contains('\0') {
        return Err(CreationFieldError::Format(field));
    }
    Ok(())
}

fn utc_instant(value: &str, field: &'static str) -> Result<DateTime<Utc>, CreationFieldError> {
    let invalid = CreationFieldError::Format(field);
    let Some(value) = value.strip_suffix('Z') else {
        return Err(invalid);
    };
    let (seconds, fraction) = value
        .split_once('.')
        .map_or((value, None), |(left, right)| (left, Some(right)));
    if seconds.len() != 19
        || seconds.starts_with("0000")
        || fraction.is_some_and(|text| {
            !(1..=6).contains(&text.len()) || !text.bytes().all(|byte| byte.is_ascii_digit())
        })
    {
        return Err(invalid);
    }
    for (index, byte) in seconds.bytes().enumerate() {
        let valid = match index {
            4 | 7 => byte == b'-',
            10 => byte == b'T',
            13 | 16 => byte == b':',
            17 => (b'0'..=b'5').contains(&byte),
            _ => byte.is_ascii_digit(),
        };
        if !valid {
            return Err(invalid);
        }
    }
    NaiveDateTime::parse_from_str(value, "%Y-%m-%dT%H:%M:%S%.f")
        .map(|instant| instant.and_utc())
        .map_err(|_| invalid)
}

#[cfg(test)]
mod tests;
