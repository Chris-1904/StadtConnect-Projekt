use std::net::IpAddr;

use hmac::{Hmac, Mac};
use sha2::Sha256;
use sqlx::PgPool;
use stadtconnect_core::{
    domain::accounts::UniversityEmail,
    ports::accounts::{RateLimitError, RateLimiter},
};
use zeroize::Zeroizing;

use super::DATABASE_TIMEOUT;

#[derive(Clone, Copy)]
pub struct RegistrationLimits {
    pub global_per_minute: i32,
    pub clients_per_hour: i32,
    pub emails_per_hour: i32,
}

pub struct PostgresRateLimiter {
    pool: PgPool,
    key: Zeroizing<[u8; 32]>,
    limits: RegistrationLimits,
}

impl PostgresRateLimiter {
    pub fn new(pool: PgPool, key: [u8; 32], limits: RegistrationLimits) -> Self {
        Self {
            pool,
            key: Zeroizing::new(key),
            limits,
        }
    }

    async fn reserve(
        &self,
        scope: &'static str,
        subject: &[u8],
        window_seconds: f64,
        quota: i32,
    ) -> Result<(), RateLimitError> {
        let mut mac = Hmac::<Sha256>::new_from_slice(self.key.as_slice())
            .expect("HMAC akzeptiert einen Schlüssel mit 32 Byte");
        mac.update(scope.as_bytes());
        mac.update(&[0]);
        mac.update(subject);
        let digest = mac.finalize().into_bytes();

        let query = sqlx::query_scalar::<_, i64>(include_str!("reserve_rate_limit.sql"))
            .bind(scope)
            .bind(digest.as_slice())
            .bind(window_seconds)
            .bind(quota)
            .fetch_one(&self.pool);
        let retry = tokio::time::timeout(DATABASE_TIMEOUT, query)
            .await
            .map_err(|_| RateLimitError::Unavailable)?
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
