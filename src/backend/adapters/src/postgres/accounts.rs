use sqlx::PgPool;
use stadtconnect_core::{
    domain::accounts::NewAccount,
    ports::accounts::{AccountRepository, AccountWriteError},
};

use super::{DATABASE_TIMEOUT, classify_read_error};

pub struct PostgresAccounts {
    pool: PgPool,
}

impl PostgresAccounts {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

impl AccountRepository for PostgresAccounts {
    async fn insert(&self, account: &NewAccount) -> Result<(), AccountWriteError> {
        let insert = sqlx::query(
            "INSERT INTO users (id, display_name, email_normalized, birth_date, password_hash, created_at)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(account.account.id.as_uuid())
        .bind(account.account.display_name.as_str())
        .bind(account.email.as_str())
        .bind(account.birth_date.as_date())
        .bind(account.password_hash.as_str())
        .bind(account.account.created_at)
        .execute(&self.pool);

        tokio::time::timeout(DATABASE_TIMEOUT, insert)
            .await
            .map_err(|_| AccountWriteError::Unavailable)?
            .map_err(|error| {
                if error.as_database_error().is_some_and(|db| {
                    db.is_unique_violation()
                        && db.constraint() == Some("users_email_normalized_key")
                }) {
                    return AccountWriteError::Conflict;
                }
                let transient_database_error = error.as_database_error().is_some_and(|db| {
                    matches!(
                        db.code().as_deref(),
                        Some("55P03" | "57014" | "40001" | "40P01")
                    )
                });
                if transient_database_error
                    || classify_read_error(error) == super::PlaceReadError::Unavailable
                {
                    AccountWriteError::Unavailable
                } else {
                    AccountWriteError::Failed
                }
            })
            .map(|_| ())
    }
}
