use std::sync::Mutex;

use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::{
    domain::{
        accounts::{DisplayName, FieldError, PasswordHash, UserId},
        sessions::{Session, SessionAccount, bearer_end, retry_seconds, session_end},
    },
    ports::sessions::Credentials,
};

use super::*;

struct Dependencies {
    known: bool,
    verdict: Result<bool, HashError>,
    events: Mutex<Vec<&'static str>>,
    failure: Option<AuthError>,
}

impl Dependencies {
    fn new(known: bool, verdict: Result<bool, HashError>) -> Self {
        Self {
            known,
            verdict,
            events: Mutex::new(Vec::new()),
            failure: None,
        }
    }

    fn record(&self, event: &'static str) {
        self.events.lock().unwrap().push(event);
    }
}

fn now() -> DateTime<Utc> {
    "2026-03-29T00:45:00Z".parse().unwrap()
}

fn session() -> Session {
    Session {
        id: Uuid::nil(),
        account: SessionAccount {
            id: UserId::from_uuid(Uuid::nil()),
            display_name: DisplayName::parse("Probe").unwrap(),
        },
        expires_at: session_end(now()),
        bearer_expires_at: bearer_end(now(), session_end(now())),
    }
}

impl CredentialRepository for &Dependencies {
    async fn credentials(&self, email: &UniversityEmail) -> Result<Option<Credentials>, AuthError> {
        assert_eq!(email.as_str(), "a@stud.th-mannheim.de");
        self.record("account");
        Ok(self.known.then(|| Credentials {
            user_id: session().account.id,
            hash: PasswordHash::from_encoded("test".into()),
        }))
    }
}

impl VerifyPassword for &Dependencies {
    async fn verify(
        &self,
        password: Password,
        stored: Option<&PasswordHash>,
    ) -> Result<PasswordVerification, HashError> {
        assert_eq!(password.as_bytes(), b"  synthetic password  ");
        self.record(if stored.is_some() {
            "verify-stored"
        } else {
            "verify-dummy"
        });
        match self.verdict {
            Ok(true) if self.failure == Some(AuthError::Internal) => Ok(
                PasswordVerification::Rehashed(PasswordHash::from_encoded("replacement".into())),
            ),
            Ok(true) => Ok(PasswordVerification::Valid),
            Ok(false) => Ok(PasswordVerification::Invalid),
            Err(HashError::Busy) => Err(HashError::Busy),
            Err(HashError::Failed) => Err(HashError::Failed),
        }
    }
}

impl SessionTokens for &Dependencies {
    fn generate(&self) -> Result<(Zeroizing<String>, [u8; 32]), AuthError> {
        self.record("generate");
        Ok((Zeroizing::new("token".into()), [4; 32]))
    }

    fn digest(&self, secret: &str) -> Option<[u8; 32]> {
        (secret == "token").then_some([4; 32])
    }
}

impl AuthRateLimiter for &Dependencies {
    async fn admit_login(&self, _: IpAddr) -> Result<(), AuthError> {
        self.record("login-limit");
        Ok(())
    }

    async fn admit_restore(&self, _: IpAddr) -> Result<(), AuthError> {
        self.record("restore-limit");
        Ok(())
    }

    async fn admit_email(&self, _: &UniversityEmail) -> Result<(), AuthError> {
        self.record("email-limit");
        if let Some(AuthError::RateLimited(retry)) = self.failure {
            return Err(AuthError::RateLimited(retry));
        }
        Ok(())
    }
}

impl SessionRepository for &Dependencies {
    async fn create(
        &self,
        _: Credentials,
        replacement: Option<PasswordHash>,
        restore: RestoreDigest,
        bearer: BearerDigest,
    ) -> Result<Session, AuthError> {
        assert_eq!((restore.0, bearer.0), ([4; 32], [4; 32]));
        assert_eq!(
            replacement.is_some(),
            self.failure == Some(AuthError::Internal)
        );
        self.record("create");
        Ok(session())
    }

    async fn restore(
        &self,
        restore: RestoreDigest,
        bearer: BearerDigest,
    ) -> Result<Session, AuthError> {
        assert_eq!((restore.0, bearer.0), ([4; 32], [4; 32]));
        self.record("restore");
        Ok(session())
    }

    async fn authenticate(&self, bearer: BearerDigest) -> Result<Authenticated, AuthError> {
        self.record("authenticate");
        let s = session();
        Ok(Authenticated::new(s.account.id, s.id, bearer))
    }

    async fn logout(&self, actor: Authenticated) -> Result<(), AuthError> {
        assert!(actor.user_id() == session().account.id);
        assert_eq!(actor.session_id(), Uuid::nil());
        assert_eq!(actor.bearer().0, [4; 32]);
        self.record("logout");
        Ok(())
    }
}

fn use_case(
    d: &Dependencies,
) -> AccountSessions<&Dependencies, &Dependencies, &Dependencies, &Dependencies, &Dependencies> {
    AccountSessions::new(
        d,
        d,
        d,
        d,
        d,
        UniversityDomains::parse("stud.th-mannheim.de,stud.hs-mannheim.de").unwrap(),
    )
}

fn input() -> LoginInput {
    LoginInput {
        email: " A@STUD.TH-MANNHEIM.DE ".into(),
        password: Zeroizing::new("  synthetic password  ".into()),
    }
}

#[tokio::test]
async fn login_admits_normalized_address_before_hashing_and_persists_only_after_verification() {
    let d = Dependencies::new(true, Ok(true));
    let use_case = use_case(&d);
    use_case
        .admit_login(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
        .await
        .unwrap();
    let grant = use_case.login(input()).await.unwrap();
    assert_eq!(grant.access.session.expires_at, session_end(now()));
    assert_eq!(
        &*d.events.lock().unwrap(),
        &[
            "login-limit",
            "email-limit",
            "account",
            "verify-stored",
            "generate",
            "generate",
            "create"
        ]
    );
}

#[tokio::test]
async fn passes_a_verified_rehash_to_the_transaction() {
    let mut d = Dependencies::new(true, Ok(true));
    d.failure = Some(AuthError::Internal);
    assert!(use_case(&d).login(input()).await.is_ok());
}

#[tokio::test]
async fn unknown_and_wrong_credentials_run_one_verification_and_never_create_sessions() {
    for (known, event) in [(true, "verify-stored"), (false, "verify-dummy")] {
        let d = Dependencies::new(known, Ok(false));
        assert_eq!(
            use_case(&d).login(input()).await.err(),
            Some(AuthError::Credentials)
        );
        assert_eq!(
            &*d.events.lock().unwrap(),
            &["email-limit", "account", event]
        );
    }
    for (hash_error, expected) in [
        (HashError::Busy, AuthError::Unavailable),
        (HashError::Failed, AuthError::Internal),
    ] {
        assert_eq!(
            use_case(&Dependencies::new(true, Err(hash_error)))
                .login(input())
                .await
                .err(),
            Some(expected)
        );
    }
}

#[tokio::test]
async fn validates_fields_and_rate_limits_before_crypto_or_persistence() {
    let mut d = Dependencies::new(true, Ok(true));
    let mut invalid = input();
    invalid.email = "a@outside.test".into();
    assert_eq!(
        use_case(&d).login(invalid).await.err(),
        Some(AuthError::Invalid(FieldError::EmailDomain))
    );
    assert!(d.events.lock().unwrap().is_empty());
    let mut invalid = input();
    invalid.password = Zeroizing::new("short".into());
    assert_eq!(
        use_case(&d).login(invalid).await.err(),
        Some(AuthError::Invalid(FieldError::PasswordLength))
    );
    d.failure = Some(AuthError::RateLimited(5));
    assert_eq!(
        use_case(&d).login(input()).await.err(),
        Some(AuthError::RateLimited(5))
    );
    assert_eq!(&*d.events.lock().unwrap(), &["email-limit", "email-limit"]);
}

#[tokio::test]
async fn restores_same_identity_and_rejects_bad_token_syntax_before_persistence() {
    let d = Dependencies::new(true, Ok(true));
    let use_case = use_case(&d);
    use_case
        .admit_restore(IpAddr::V4(std::net::Ipv4Addr::LOCALHOST))
        .await
        .unwrap();
    assert_eq!(
        use_case.restore("invalid").await.err(),
        Some(AuthError::NotRestorable)
    );
    assert_eq!(
        use_case.authenticate("invalid").await.err(),
        Some(AuthError::InvalidBearer)
    );
    let grant = use_case.restore("token").await.unwrap();
    let actor = use_case.authenticate("token").await.unwrap();
    assert_eq!(grant.session.id, actor.session_id());
    use_case.logout(actor).await.unwrap();
    assert_eq!(
        &*d.events.lock().unwrap(),
        &[
            "restore-limit",
            "generate",
            "restore",
            "authenticate",
            "logout"
        ]
    );
}

#[test]
fn duration_is_absolute_across_dst_and_bearer_is_clipped_to_session() {
    let now = now();
    let expiry = session_end(now);
    assert_eq!(expiry - now, TimeDelta::hours(24));
    assert_eq!(bearer_end(now, expiry) - now, TimeDelta::minutes(10));
    assert_eq!(
        bearer_end(expiry - TimeDelta::microseconds(1), expiry),
        expiry
    );
    assert_eq!(retry_seconds(now, now + TimeDelta::microseconds(1)), 1);
    assert_eq!(retry_seconds(now, now + TimeDelta::milliseconds(1001)), 2);
    assert_eq!(retry_seconds(now, now + TimeDelta::seconds(2)), 2);
}
