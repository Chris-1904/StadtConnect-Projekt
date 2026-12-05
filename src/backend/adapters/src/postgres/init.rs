use sqlx::{Connection, Executor, PgConnection};

use super::{CATALOG, InitError, MIGRATOR, SEED, options, validate_seed};

// Dieselbe datenbankweite Sperre schützt Provisioning, Migration, Grants und Seed.
// SQLx verwendet zusätzlich seine eigene Sperre für die Migrationshistorie.
const INIT_LOCK: i64 = 0x5354_4144_5443_4f4e;

async fn connect_init(database_url: &str, role: &'static str) -> Result<PgConnection, InitError> {
    let options = options(database_url)?;
    if role != "bootstrap" && options.get_username() != role {
        return Err(InitError::Role);
    }
    tokio::time::timeout(
        super::DATABASE_TIMEOUT,
        PgConnection::connect_with(&options),
    )
    .await
    .map_err(|_| InitError::Connect)?
    .map_err(|_| InitError::Connect)
}

pub async fn provision(
    database_url: &str,
    migrator_password: &str,
    app_password: &str,
) -> Result<(), InitError> {
    let mut connection = connect_init(database_url, "bootstrap").await?;
    let mut transaction = connection.begin().await.map_err(|_| InitError::Provision)?;
    transaction
        .execute(
            "SET LOCAL search_path = pg_catalog, pg_temp;
                  SET LOCAL lock_timeout = '60s';
                  SET LOCAL statement_timeout = '65s';
                  SET LOCAL password_encryption = 'scram-sha-256';
                  SET LOCAL log_statement = 'none';
                  SET LOCAL log_min_error_statement = 'panic';
                  SET LOCAL log_parameter_max_length = 0;
                  SET LOCAL log_parameter_max_length_on_error = 0;
                  SET LOCAL log_error_verbosity = 'terse';",
        )
        .await
        .map_err(|_| InitError::Provision)?;
    sqlx::query("SELECT pg_advisory_xact_lock($1)")
        .bind(INIT_LOCK)
        .execute(&mut *transaction)
        .await
        .map_err(|_| InitError::Provision)?;
    sqlx::query(
        "SELECT set_config('stadtconnect.migrator_password', $1, true),
                set_config('stadtconnect.app_password', $2, true)",
    )
    .bind(migrator_password)
    .bind(app_password)
    .execute(&mut *transaction)
    .await
    .map_err(|_| InitError::Provision)?;
    transaction
        .execute(include_str!("provision.sql"))
        .await
        .map_err(|_| InitError::Provision)?;
    transaction.commit().await.map_err(|_| InitError::Provision)
}

pub async fn migrate(database_url: &str) -> Result<u64, InitError> {
    let mut connection = connect_init(database_url, "stadtconnect_migrator").await?;
    connection
        .execute(
            "SET search_path = public, pg_temp;
                  SET lock_timeout = '60s';
                  SET statement_timeout = '65s';
                  SET ROLE stadtconnect_owner;",
        )
        .await
        .map_err(|_| InitError::Role)?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(INIT_LOCK)
        .execute(&mut connection)
        .await
        .map_err(|_| InitError::Migrate)?;

    MIGRATOR
        .run_direct(&mut connection)
        .await
        .map_err(|_| InitError::Migrate)?;
    let mut transaction = connection.begin().await.map_err(|_| InitError::Migrate)?;
    transaction
        .execute(include_str!("grants.sql"))
        .await
        .map_err(|_| InitError::Grants)?;
    let inserted = seed_places(&mut *transaction, CATALOG).await?;
    transaction.commit().await.map_err(|_| InitError::Migrate)?;
    connection.close().await.map_err(|_| InitError::Migrate)?;
    Ok(inserted)
}

pub(super) async fn seed_places<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    catalog: &str,
) -> Result<u64, InitError> {
    validate_seed(catalog)?;
    sqlx::query(SEED)
        .bind(catalog)
        .execute(executor)
        .await
        .map(|result| result.rows_affected())
        .map_err(|_| InitError::Seed)
}
