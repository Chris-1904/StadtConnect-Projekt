use std::sync::{Arc, Mutex};

use chrono::{DateTime, Utc};
use zeroize::Zeroizing;

use crate::domain::accounts::{FieldError, PasswordHash};

use super::*;

#[derive(Clone, Default)]
struct Calls(Arc<Mutex<Vec<&'static str>>>);

impl Calls {
    fn push(&self, call: &'static str) {
        self.0.lock().unwrap().push(call);
    }

    fn assert(&self, expected: &[&str]) {
        assert_eq!(&*self.0.lock().unwrap(), expected);
    }
}

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        "2026-02-28T23:00:00Z".parse().unwrap()
    }
}

struct Repo(Calls, Option<AccountWriteError>);

impl AccountRepository for Repo {
    async fn insert(&self, account: &NewAccount) -> Result<(), AccountWriteError> {
        self.0.push("insert");
        assert_eq!(account.email.as_str(), "test+alias@stud.th-mannheim.de");
        assert_eq!(account.birth_date.as_date().to_string(), "2008-02-29");
        assert_eq!(account.password_hash.as_str(), "synthetic-phc");
        assert_eq!(account.account.created_at, FixedClock.now());
        self.1.map_or(Ok(()), Err)
    }
}

struct Hash(Calls, Option<HashError>);

impl PasswordHasher for Hash {
    async fn hash(&self, password: Password) -> Result<PasswordHash, HashError> {
        self.0.push("hash");
        assert_eq!(password.as_bytes(), b" a synthetic test pass ");
        match self.1 {
            Some(HashError::Busy) => Err(HashError::Busy),
            Some(HashError::Failed) => Err(HashError::Failed),
            None => Ok(PasswordHash::from_encoded("synthetic-phc".into())),
        }
    }
}

struct Limits(Calls, Option<u64>);

impl RateLimiter for Limits {
    async fn reserve_client(&self, _: IpAddr) -> Result<(), RateLimitError> {
        self.0.push("source");
        if self.1 == Some(0) {
            return Err(RateLimitError::Unavailable);
        }
        Ok(())
    }

    async fn reserve_email(&self, email: &UniversityEmail) -> Result<(), RateLimitError> {
        self.0.push("email");
        assert_eq!(email.as_str(), "test+alias@stud.th-mannheim.de");
        match self.1 {
            Some(retry_after) => Err(RateLimitError::Limited { retry_after }),
            None => Ok(()),
        }
    }
}

type UseCase = RegisterUniversityAccount<Repo, Hash, Limits, FixedClock>;

fn setup(
    repo: Option<AccountWriteError>,
    hash: Option<HashError>,
    limit: Option<u64>,
) -> (UseCase, Calls) {
    let calls = Calls::default();
    let service = RegisterUniversityAccount::new(
        Repo(calls.clone(), repo),
        Hash(calls.clone(), hash),
        Limits(calls.clone(), limit),
        FixedClock,
        UniversityDomains::parse(&UNIVERSITY_DOMAINS.join(",")).unwrap(),
    );
    (service, calls)
}

fn input() -> RegistrationInput {
    RegistrationInput {
        display_name: " Testperson ".into(),
        email: " TEST+Alias@Stud.TH-Mannheim.DE ".into(),
        birth_date: "2008-02-29".into(),
        password: Zeroizing::new(" a synthetic test pass ".into()),
    }
}

use crate::domain::accounts::UNIVERSITY_DOMAINS;

#[tokio::test]
async fn orchestrates_source_email_hash_and_write_and_returns_only_account_summary() {
    let (service, calls) = setup(None, None, None);
    service
        .admit_client("127.0.0.1".parse().unwrap())
        .await
        .unwrap();
    let account = service.register(input()).await.ok().unwrap();
    assert_eq!(account.display_name.as_str(), "Testperson");
    assert_eq!(account.created_at, FixedClock.now());
    assert_eq!(account.id.as_uuid().get_version_num(), 4);
    calls.assert(&["source", "email", "hash", "insert"]);
}

#[tokio::test]
async fn blocks_invalid_inputs_and_limits_before_hash_or_write() {
    let (service, calls) = setup(None, None, Some(0));
    assert_eq!(
        service.admit_client("127.0.0.1".parse().unwrap()).await,
        Err(RegistrationError::Unavailable)
    );
    calls.assert(&["source"]);

    let (service, calls) = setup(None, None, Some(39));
    assert_eq!(
        service.register(input()).await.err(),
        Some(RegistrationError::RateLimited { retry_after: 39 })
    );
    calls.assert(&["email"]);

    let (service, calls) = setup(None, None, None);
    let mut invalid = input();
    invalid.email = "synthetic@example.invalid".into();
    assert_eq!(
        service.register(invalid).await.err(),
        Some(RegistrationError::Invalid(FieldError::EmailDomain))
    );
    calls.assert(&[]);

    let (service, calls) = setup(None, None, None);
    let mut invalid = input();
    invalid.display_name = " ".into();
    assert_eq!(
        service.register(invalid).await.err(),
        Some(RegistrationError::Invalid(FieldError::DisplayNameLength))
    );
    let mut invalid = input();
    invalid.birth_date = "2008-03-02".into();
    assert_eq!(
        service.register(invalid).await.err(),
        Some(RegistrationError::Invalid(FieldError::MinimumAge))
    );
    let mut invalid = input();
    invalid.password = Zeroizing::new("short".into());
    assert_eq!(
        service.register(invalid).await.err(),
        Some(RegistrationError::Invalid(FieldError::PasswordLength))
    );
    calls.assert(&["email", "email", "email"]);
}

#[tokio::test]
async fn classifies_hash_and_repository_failures() {
    for (error, expected) in [
        (HashError::Busy, RegistrationError::Unavailable),
        (HashError::Failed, RegistrationError::Internal),
    ] {
        let (service, calls) = setup(None, Some(error), None);
        assert_eq!(service.register(input()).await.err(), Some(expected));
        calls.assert(&["email", "hash"]);
    }
    for (error, expected) in [
        (AccountWriteError::Conflict, RegistrationError::Conflict),
        (
            AccountWriteError::Unavailable,
            RegistrationError::Unavailable,
        ),
        (AccountWriteError::Failed, RegistrationError::Internal),
    ] {
        let (service, calls) = setup(Some(error), None, None);
        assert_eq!(service.register(input()).await.err(), Some(expected));
        calls.assert(&["email", "hash", "insert"]);
    }
}
