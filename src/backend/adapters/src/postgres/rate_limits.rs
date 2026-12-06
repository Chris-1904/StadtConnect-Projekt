use std::net::IpAddr;

use chrono::{DateTime, Utc};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use sqlx::{PgExecutor, PgPool};
use stadtconnect_core::{
    domain::accounts::UniversityEmail,
    ports::{
        accounts::{RateLimitError, RateLimiter},
        sessions::{AuthError, AuthRateLimiter},
    },
};
use zeroize::Zeroizing;

use super::DATABASE_TIMEOUT;

#[derive(Clone, Copy)]
pub struct RegistrationLimits {
    pub global_per_minute: i32,
    pub clients_per_hour: i32,
    pub emails_per_hour: i32,
}

#[derive(Clone, Copy)]
pub struct SessionLimits {
    pub login_global_per_minute: i32,
    pub login_clients_per_15_minutes: i32,
    pub login_emails_per_15_minutes: i32,
    pub restore_global_per_minute: i32,
    pub restore_clients_per_minute: i32,
    pub restore_sessions_per_minute: i32,
}

impl Default for SessionLimits {
    fn default() -> Self {
        Self {
            login_global_per_minute: 120,
            login_clients_per_15_minutes: 20,
            login_emails_per_15_minutes: 10,
            restore_global_per_minute: 300,
            restore_clients_per_minute: 60,
            restore_sessions_per_minute: 20,
        }
    }
}

#[derive(Clone)]
pub struct PostgresRateLimiter {
    pool: PgPool,
    key: Zeroizing<[u8; 32]>,
    limits: RegistrationLimits,
    sessions: SessionLimits,
}

impl PostgresRateLimiter {
    pub fn new(pool: PgPool, key: [u8; 32], limits: RegistrationLimits) -> Self {
        Self {
            pool,
            key: Zeroizing::new(key),
            limits,
            sessions: SessionLimits::default(),
        }
    }

    pub fn with_session_limits(mut self, limits: SessionLimits) -> Self {
        self.sessions = limits;
        self
    }

    async fn reserve(
        &self,
        scope: &'static str,
        subject: &[u8],
        window_seconds: f64,
        quota: i32,
    ) -> Result<(), RateLimitError> {
        tokio::time::timeout(
            DATABASE_TIMEOUT,
            self.reserve_on(&self.pool, scope, subject, window_seconds, quota, None),
        )
        .await
        .map_err(|_| RateLimitError::Unavailable)?
    }

    async fn reserve_on<'e>(
        &self,
        executor: impl PgExecutor<'e>,
        scope: &'static str,
        subject: &[u8],
        window_seconds: f64,
        quota: i32,
        now: Option<DateTime<Utc>>,
    ) -> Result<(), RateLimitError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.key.as_slice())
            .expect("HMAC akzeptiert einen Schlüssel mit 32 Byte");
        mac.update(scope.as_bytes());
        mac.update(&[0]);
        mac.update(subject);
        let digest = mac.finalize().into_bytes();

        let retry = sqlx::query_scalar::<_, i64>(include_str!("reserve_rate_limit.sql"))
            .bind(scope)
            .bind(digest.as_slice())
            .bind(window_seconds)
            .bind(quota)
            .bind(now)
            .fetch_one(executor)
            .await
            .map_err(|_| RateLimitError::Unavailable)?;
        if retry > 0 {
            return Err(RateLimitError::Limited {
                retry_after: retry as u64,
            });
        }
        Ok(())
    }
}

impl RateLimiter for PostgresRateLimiter {
    async fn reserve_client(&self, client: IpAddr) -> Result<(), RateLimitError> {
        self.reserve("register-global", b"", 60.0, self.limits.global_per_minute)
            .await?;
        let client = client.to_canonical().to_string();
        self.reserve(
            "register-client",
            client.as_bytes(),
            3600.0,
            self.limits.clients_per_hour,
        )
        .await
    }

    async fn reserve_email(&self, email: &UniversityEmail) -> Result<(), RateLimitError> {
        self.reserve(
            "register-email",
            email.as_str().as_bytes(),
            3600.0,
            self.limits.emails_per_hour,
        )
        .await
    }
}

fn auth_limit_error(error: RateLimitError) -> AuthError {
    match error {
        RateLimitError::Limited { retry_after } => AuthError::RateLimited(retry_after),
        RateLimitError::Unavailable => AuthError::Unavailable,
    }
}

impl AuthRateLimiter for PostgresRateLimiter {
    async fn admit_login(&self, source: IpAddr) -> Result<(), AuthError> {
        self.reserve(
            "login-global",
            b"",
            60.0,
            self.sessions.login_global_per_minute,
        )
        .await
        .map_err(auth_limit_error)?;
        self.reserve(
            "login-client",
            source.to_canonical().to_string().as_bytes(),
            900.0,
            self.sessions.login_clients_per_15_minutes,
        )
        .await
        .map_err(auth_limit_error)?;
        Ok(())
    }

    async fn admit_restore(&self, source: IpAddr) -> Result<(), AuthError> {
        self.reserve(
            "restore-global",
            b"",
            60.0,
            self.sessions.restore_global_per_minute,
        )
        .await
        .map_err(auth_limit_error)?;
        self.reserve(
            "restore-client",
            source.to_canonical().to_string().as_bytes(),
            60.0,
            self.sessions.restore_clients_per_minute,
        )
        .await
        .map_err(auth_limit_error)?;
        Ok(())
    }

    async fn admit_email(&self, email: &UniversityEmail) -> Result<(), AuthError> {
        self.reserve(
            "login-email",
            email.as_str().as_bytes(),
            900.0,
            self.sessions.login_emails_per_15_minutes,
        )
        .await
        .map_err(auth_limit_error)?;
        Ok(())
    }
}

impl PostgresRateLimiter {
    pub(super) async fn admit_session(
        &self,
        connection: &mut sqlx::PgConnection,
        session_id: uuid::Uuid,
        now: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        self.reserve_on(
            connection,
            "restore-session",
            session_id.as_bytes(),
            60.0,
            self.sessions.restore_sessions_per_minute,
            Some(now),
        )
        .await
        .map_err(auth_limit_error)?;
        Ok(())
    }
}

pub async fn clean_expired(pool: &PgPool) -> Result<u64, RateLimitError> {
    let query = sqlx::query(
        "DELETE FROM rate_limit_buckets AS bucket
         USING (
             SELECT scope, key_digest, window_started_at
             FROM rate_limit_buckets WHERE expires_at <= statement_timestamp()
             ORDER BY expires_at LIMIT 500 FOR UPDATE SKIP LOCKED
         ) AS expired
         WHERE (bucket.scope, bucket.key_digest, bucket.window_started_at) =
               (expired.scope, expired.key_digest, expired.window_started_at)",
    )
    .execute(pool);
    tokio::time::timeout(DATABASE_TIMEOUT, query)
        .await
        .map_err(|_| RateLimitError::Unavailable)?
        .map(|result| result.rows_affected())
        .map_err(|_| RateLimitError::Unavailable)
}

impl stadtconnect_core::ports::meetups::GuestReadLimiter for PostgresRateLimiter {
    async fn admit_guest_read(&self, source: IpAddr) -> Result<(), RateLimitError> {
        self.reserve("meetup-read-global", b"", 60.0, 600).await?;
        self.reserve(
            "meetup-read-client",
            source.to_canonical().to_string().as_bytes(),
            60.0,
            120,
        )
        .await
    }
}

impl stadtconnect_core::ports::meetups::MeetupWriteLimiter for PostgresRateLimiter {
    async fn admit_meetup_write(
        &self,
        account: stadtconnect_core::domain::accounts::UserId,
    ) -> Result<(), RateLimitError> {
        self.reserve(
            "meetup-write-account",
            account.as_uuid().as_bytes(),
            60.0,
            60,
        )
        .await
    }
}
