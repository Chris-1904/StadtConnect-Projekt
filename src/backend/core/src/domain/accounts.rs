use chrono::{DateTime, Datelike, NaiveDate, Utc};
use chrono_tz::Europe::Berlin;
use uuid::Uuid;
use zeroize::Zeroizing;

pub const UNIVERSITY_DOMAINS: [&str; 2] = ["stud.th-mannheim.de", "stud.hs-mannheim.de"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct UserId(Uuid);

impl UserId {
    pub fn from_uuid(value: Uuid) -> Self {
        Self(value)
    }

    pub fn as_uuid(self) -> Uuid {
        self.0
    }
}

pub struct RegisteredAccount {
    pub id: UserId,
    pub display_name: DisplayName,
    pub created_at: DateTime<Utc>,
}

pub struct NewAccount {
    pub account: RegisteredAccount,
    pub email: UniversityEmail,
    pub birth_date: BirthDate,
    pub password_hash: PasswordHash,
}

pub struct DisplayName(String);

impl DisplayName {
    pub fn parse(input: &str) -> Result<Self, FieldError> {
        let name = input.trim();
        if !(1..=80).contains(&name.chars().count()) {
            return Err(FieldError::DisplayNameLength);
        }
        if name.chars().any(char::is_control) {
            return Err(FieldError::DisplayNameFormat);
        }
        Ok(Self(name.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone)]
pub struct UniversityDomains(Vec<String>);

impl UniversityDomains {
    pub fn parse(input: &str) -> Option<Self> {
        let mut domains = Vec::new();
        for entry in input.split(',') {
            let domain = entry.trim().to_ascii_lowercase();
            if !UNIVERSITY_DOMAINS.contains(&domain.as_str()) || domains.contains(&domain) {
                return None;
            }
            domains.push(domain);
        }
        Some(Self(domains))
    }
}

pub struct UniversityEmail(String);

impl UniversityEmail {
    pub fn parse(input: &str, domains: &UniversityDomains) -> Result<Self, FieldError> {
        let email = input.trim();
        if !email.is_ascii() || email.len() > 254 {
            return Err(FieldError::EmailFormat);
        }
        let (local, domain) = email.split_once('@').ok_or(FieldError::EmailFormat)?;
        if local.len() > 64
            || !local.split('.').all(|atom| {
                !atom.is_empty()
                    && atom.bytes().all(|byte| {
                        byte.is_ascii_alphanumeric() || b"!#$%&'*+-/=?^_`{|}~".contains(&byte)
                    })
            })
            || !domain.split('.').all(|label| {
                !label.is_empty()
                    && label.len() <= 63
                    && !label.starts_with('-')
                    && !label.ends_with('-')
                    && label
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
        {
            return Err(FieldError::EmailFormat);
        }
        if !domains.0.contains(&domain.to_ascii_lowercase()) {
            return Err(FieldError::EmailDomain);
        }
        Ok(Self(email.to_ascii_lowercase()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

pub struct BirthDate(NaiveDate);

impl BirthDate {
    pub fn parse(input: &str, now: DateTime<Utc>) -> Result<Self, FieldError> {
        let bytes = input.as_bytes();
        if bytes.len() != 10
            || bytes[4] != b'-'
            || bytes[7] != b'-'
            || !bytes[..4]
                .iter()
                .chain(&bytes[5..7])
                .chain(&bytes[8..])
                .all(u8::is_ascii_digit)
        {
            return Err(FieldError::BirthDateFormat);
        }
        let birth = NaiveDate::parse_from_str(input, "%Y-%m-%d")
            .ok()
            .filter(|date| date.year() >= 1)
            .ok_or(FieldError::BirthDateFormat)?;
        let today = now.with_timezone(&Berlin).date_naive();
        if birth > today {
            return Err(FieldError::BirthDateInFuture);
        }
        let adulthood = birth.with_year(birth.year() + 18).unwrap_or_else(|| {
            // Der 29. Februar führt im Nichtschaltjahr zum 1. März.
            NaiveDate::from_ymd_opt(birth.year() + 18, 3, 1).expect("gültiger 1. März")
        });
        if today < adulthood {
            return Err(FieldError::MinimumAge);
        }
        Ok(Self(birth))
    }

    pub fn as_date(&self) -> NaiveDate {
        self.0
    }
}

pub struct Password(Zeroizing<String>);

impl Password {
    pub fn validate(input: Zeroizing<String>) -> Result<Self, FieldError> {
        if !(15..=128).contains(&input.chars().count()) {
            return Err(FieldError::PasswordLength);
        }
        Ok(Self(input))
    }

    pub fn as_bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

pub struct PasswordHash(Zeroizing<String>);

impl PasswordHash {
    pub fn from_encoded(encoded: String) -> Self {
        Self(Zeroizing::new(encoded))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldError {
    DisplayNameLength,
    DisplayNameFormat,
    EmailFormat,
    EmailDomain,
    BirthDateFormat,
    BirthDateInFuture,
    MinimumAge,
    PasswordLength,
}

#[cfg(test)]
mod tests;
