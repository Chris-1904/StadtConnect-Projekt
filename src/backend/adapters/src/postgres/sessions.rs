use std::future::Future;

use chrono::{DateTime, Utc};
use sqlx::{PgConnection, PgPool};
use stadtconnect_core::{
    domain::{
        accounts::{DisplayName, PasswordHash, UserId},
        sessions::{
            Authenticated, BearerDigest, MAX_ACCESS_TOKENS, MAX_SESSIONS, RestoreDigest, Session,
            SessionAccount, bearer_end, retry_seconds, session_end,
        },
    },
    ports::sessions::{Credentials, SessionRepository},
};
use uuid::Uuid;

pub(super) use stadtconnect_core::ports::sessions::AuthError;

use super::{DATABASE_TIMEOUT, PostgresRateLimiter, classify_read_error};

#[derive(Clone)]
pub struct PostgresSessions {
    pool: PgPool,
    limits: PostgresRateLimiter,
    #[cfg(test)]
    clock: Option<std::sync::Arc<dyn stadtconnect_core::ports::time::Clock>>,
}

impl PostgresSessions {
    pub fn new(pool: PgPool, limits: PostgresRateLimiter) -> Self {
        Self {
            pool,
            limits,
            #[cfg(test)]
            clock: None,
        }
    }

    async fn transaction_time(
        &self,
        connection: &mut PgConnection,
    ) -> Result<DateTime<Utc>, AuthError> {
        if let Some(now) = self.test_time() {
            return Ok(now);
        }
        sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(connection)
            .await
            .map_err(database_error)
    }

    fn test_time(&self) -> Option<DateTime<Utc>> {
        #[cfg(test)]
        if let Some(clock) = &self.clock {
            return Some(clock.now());
        }
        None
    }
}

impl SessionRepository for PostgresSessions {
    async fn create(
        &self,
        credentials: Credentials,
        replacement: Option<PasswordHash>,
        restore: RestoreDigest,
        bearer: BearerDigest,
    ) -> Result<Session, AuthError> {
        database_operation(async {
            let mut tx = self.pool.begin().await.map_err(database_error)?;
            let account = sqlx::query_as::<_, (String, bool)>(
                "SELECT display_name, password_hash = $2 FROM users WHERE id = $1 FOR NO KEY UPDATE",
            )
            .bind(credentials.user_id.as_uuid())
            .bind(credentials.hash.as_str())
            .fetch_optional(&mut *tx).await.map_err(database_error)?;
            let Some((display_name, true)) = account else { return Err(AuthError::Credentials); };
            let now = self.transaction_time(&mut tx).await?;
            let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1 AND expires_at > $2")
                .bind(credentials.user_id.as_uuid())
                .bind(now)
                .fetch_one(&mut *tx).await.map_err(database_error)?;
            if count >= MAX_SESSIONS {
                return Err(AuthError::SessionLimit);
            }
            if let Some(replacement) = replacement {
                sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2 AND password_hash = $3")
                    .bind(replacement.as_str()).bind(credentials.user_id.as_uuid()).bind(credentials.hash.as_str())
                    .execute(&mut *tx).await.map_err(database_error)?;
            }
            let id = Uuid::new_v4();
            let expires_at = session_end(now);
            sqlx::query("INSERT INTO sessions (id, user_id, restore_token_hash, created_at, expires_at) VALUES ($1, $2, $3, $4, $5)")
                .bind(id).bind(credentials.user_id.as_uuid()).bind(restore.0.as_slice()).bind(now).bind(expires_at)
                .execute(&mut *tx).await.map_err(database_error)?;
            let session = issue(&mut tx, id, credentials.user_id, &display_name, now, expires_at, bearer).await?;
            tx.commit().await.map_err(database_error)?;
            Ok(session)
        }).await
    }

    async fn restore(
        &self,
        restore: RestoreDigest,
        bearer: BearerDigest,
    ) -> Result<Session, AuthError> {
        database_operation(async {
            let mut tx = self.pool.begin().await.map_err(database_error)?;
            let session = sqlx::query_as::<_, (Uuid, Uuid, DateTime<Utc>)>(
                "SELECT id, user_id, expires_at FROM sessions WHERE restore_token_hash = $1 FOR NO KEY UPDATE",
            )
            .bind(restore.0.as_slice()).fetch_optional(&mut *tx).await.map_err(database_error)?;
            let (id, user_id, expires_at) = session.ok_or(AuthError::NotRestorable)?;
            let now = self.transaction_time(&mut tx).await?;
            if expires_at <= now {
                return Err(AuthError::NotRestorable);
            }

            self.limits.admit_session(&mut tx, id, now).await?;
            sqlx::query("DELETE FROM session_access_tokens WHERE session_id = $1 AND expires_at <= $2")
                .bind(id).bind(now).execute(&mut *tx).await.map_err(database_error)?;
            let (count, earliest): (i64, Option<DateTime<Utc>>) = sqlx::query_as(
                "SELECT count(*), min(expires_at) FROM session_access_tokens WHERE session_id = $1",
            )
            .bind(id).fetch_one(&mut *tx).await.map_err(database_error)?;
            if count >= MAX_ACCESS_TOKENS {
                let retry = retry_seconds(now, earliest.ok_or(AuthError::Internal)?);
                tx.commit().await.map_err(database_error)?;
                return Err(AuthError::TokenLimit(retry));
            }
            let display_name: String = sqlx::query_scalar("SELECT display_name FROM users WHERE id = $1")
                .bind(user_id).fetch_one(&mut *tx).await.map_err(database_error)?;
            let session = issue(&mut tx, id, UserId::from_uuid(user_id), &display_name, now, expires_at, bearer).await?;
            tx.commit().await.map_err(database_error)?;
            Ok(session)
        }).await
    }

    async fn authenticate(&self, bearer: BearerDigest) -> Result<Authenticated, AuthError> {
        database_operation(async {
            let identity = sqlx::query_as::<_, (Uuid, Uuid)>(
                "SELECT s.user_id, s.id FROM session_access_tokens AS t
                 JOIN sessions AS s ON s.id = t.session_id
                 WHERE t.token_hash = $1
                   AND t.expires_at > coalesce($2::timestamptz, statement_timestamp())
                   AND s.expires_at > coalesce($2::timestamptz, statement_timestamp())",
            )
            .bind(bearer.0.as_slice())
            .bind(self.test_time())
            .fetch_optional(&self.pool)
            .await
            .map_err(database_error)?;
            let (user_id, session_id) = identity.ok_or(AuthError::InvalidBearer)?;
            Ok(Authenticated::new(
                UserId::from_uuid(user_id),
                session_id,
                bearer,
            ))
        })
        .await
    }

    async fn logout(&self, actor: Authenticated) -> Result<(), AuthError> {
        database_operation(async {
            let mut tx = self.pool.begin().await.map_err(database_error)?;
            self.lock_and_revalidate(&mut tx, &actor).await?;
            sqlx::query("DELETE FROM sessions WHERE id = $1")
                .bind(actor.session_id())
                .execute(&mut *tx)
                .await
                .map_err(database_error)?;
            tx.commit().await.map_err(database_error)?;
            Ok(())
        })
        .await
    }
}

impl PostgresSessions {
    /// Innerhalb derselben Transaktion vor fachlichen Schreiboperationen aufrufen.
    pub async fn lock_and_revalidate(
        &self,
        transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        actor: &Authenticated,
    ) -> Result<(), AuthError> {
        let session_end: Option<DateTime<Utc>> = sqlx::query_scalar(
            "SELECT expires_at FROM sessions WHERE id = $1 AND user_id = $2 FOR NO KEY UPDATE",
        )
        .bind(actor.session_id())
        .bind(actor.user_id().as_uuid())
        .fetch_optional(&mut **transaction)
        .await
        .map_err(database_error)?;
        session_end.ok_or(AuthError::InvalidBearer)?;
        let now = self.transaction_time(transaction).await?;
        self.revalidate_locked(transaction, actor, now).await
    }

    /// Prüft die Gültigkeit erneut, wenn der Aufrufer die Elternsitzung bereits gesperrt hat.
    pub(super) async fn revalidate_locked(
        &self,
        transaction: &mut sqlx::Transaction<'_, sqlx::Postgres>,
        actor: &Authenticated,
        now: DateTime<Utc>,
    ) -> Result<(), AuthError> {
        let valid: bool = sqlx::query_scalar(
            "SELECT EXISTS (
                SELECT FROM session_access_tokens t JOIN sessions s ON s.id = t.session_id
                WHERE t.token_hash = $1 AND s.id = $2 AND s.user_id = $3
                    AND t.expires_at > $4 AND s.expires_at > $4
            )",
        )
        .bind(actor.bearer().0.as_slice())
        .bind(actor.session_id())
        .bind(actor.user_id().as_uuid())
        .bind(now)
        .fetch_one(&mut **transaction)
        .await
        .map_err(database_error)?;
        if !valid {
            return Err(AuthError::InvalidBearer);
        }
        Ok(())
    }
}

async fn issue(
    connection: &mut PgConnection,
    id: Uuid,
    user_id: UserId,
    display_name: &str,
    now: DateTime<Utc>,
    expires_at: DateTime<Utc>,
    bearer: BearerDigest,
) -> Result<Session, AuthError> {
    let display_name = DisplayName::parse(display_name).map_err(|_| AuthError::Internal)?;
    let bearer_expires_at = bearer_end(now, expires_at);
    sqlx::query("INSERT INTO session_access_tokens (token_hash, session_id, issued_at, expires_at) VALUES ($1, $2, $3, $4)")
        .bind(bearer.0.as_slice()).bind(id).bind(now).bind(bearer_expires_at)
        .execute(connection).await.map_err(database_error)?;
    Ok(Session {
        id,
        account: SessionAccount {
            id: user_id,
            display_name,
        },
        expires_at,
        bearer_expires_at,
    })
}

pub async fn clean_expired_sessions(pool: &PgPool) -> Result<(u64, u64), AuthError> {
    database_operation(async {
        let sessions = sqlx::query(
            "DELETE FROM sessions WHERE id IN (
                SELECT id FROM sessions WHERE expires_at <= statement_timestamp()
                ORDER BY expires_at LIMIT 100 FOR UPDATE SKIP LOCKED
            )",
        ).execute(pool).await.map_err(database_error)?;
        let tokens = sqlx::query(
            "DELETE FROM session_access_tokens WHERE token_hash IN (
                SELECT token_hash FROM session_access_tokens WHERE expires_at <= statement_timestamp()
                ORDER BY expires_at LIMIT 500
            )",
        ).execute(pool).await.map_err(database_error)?;
        Ok((sessions.rows_affected(), tokens.rows_affected()))
    }).await
}

pub(super) async fn database_operation<T>(
    operation: impl Future<Output = Result<T, AuthError>>,
) -> Result<T, AuthError> {
    tokio::time::timeout(DATABASE_TIMEOUT, operation)
        .await
        .map_err(|_| AuthError::Unavailable)?
}

pub(super) fn database_error(error: sqlx::Error) -> AuthError {
    let transient = error.as_database_error().is_some_and(|db| {
        matches!(
            db.code().as_deref(),
            Some("55P03" | "57014" | "40001" | "40P01")
        )
    });
    if transient || classify_read_error(error) == super::PlaceReadError::Unavailable {
        AuthError::Unavailable
    } else {
        AuthError::Internal
    }
}

#[cfg(test)]
pub(super) mod tests;
