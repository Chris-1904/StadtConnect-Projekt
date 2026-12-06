//! PostgreSQL-Adapter für den Ortskatalog und seine Initialisierung.

use std::{fmt, str::FromStr, time::Duration};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::{
    ConnectOptions, Executor, PgPool,
    migrate::Migrator,
    postgres::{PgConnectOptions, PgPoolOptions},
    types::Json,
};
use stadtconnect_core::{
    domain::{Place, PlaceSource, is_valid_initial_catalog},
    ports::{PlaceReadError, PlaceRepository},
};

mod accounts;
mod init;
mod meetups;
mod rate_limits;
mod sessions;
pub use accounts::PostgresAccounts;
pub use init::{migrate, provision};
pub use meetups::{PostgresMeetupWriter, PostgresMeetups, PostgresParticipations};
#[cfg(test)]
#[path = "meetups/tests.rs"]
mod meetup_tests;
pub use rate_limits::{PostgresRateLimiter, RegistrationLimits, SessionLimits, clean_expired};
pub use sessions::{PostgresSessions, clean_expired_sessions};

const CATALOG: &str = include_str!("../../../../../StadtConnect/data/catalog.json");
const SEED: &str = include_str!("seed_places.sql");
const MIGRATOR: Migrator = sqlx::migrate!("./migrations");
const DATABASE_TIMEOUT: Duration = Duration::from_secs(3);

pub struct PostgresPlaces {
    pool: PgPool,
}

impl PostgresPlaces {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn options(database_url: &str) -> Result<PgConnectOptions, InitError> {
    PgConnectOptions::from_str(database_url)
        .map(ConnectOptions::disable_statement_logging)
        .map_err(|_| InitError::InvalidUrl)
}

pub async fn connect_app(database_url: &str) -> Result<PgPool, InitError> {
    let options = options(database_url)?;
    if options.get_username() != "stadtconnect_app" {
        return Err(InitError::Role);
    }
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(DATABASE_TIMEOUT)
        .after_connect(|connection, _| {
            Box::pin(async move {
                connection
                    .execute(
                        "SET search_path = public, pg_temp;
                                SET default_transaction_isolation = 'read committed';
                                SET lock_timeout = '1s';
                                SET statement_timeout = '2s';",
                    )
                    .await?;
                Ok(())
            })
        })
        .connect_with(options)
        .await
        .map_err(|_| InitError::Connect)
}

pub async fn is_ready(pool: &PgPool) -> bool {
    let query = sqlx::query_scalar::<_, bool>(include_str!("readiness.sql")).fetch_one(pool);
    matches!(
        tokio::time::timeout(DATABASE_TIMEOUT, query).await,
        Ok(Ok(true))
    )
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SeedCatalog<'a> {
    schema_version: u32,
    #[serde(borrow)]
    items: Vec<SeedPlace<'a>>,
}

#[derive(Deserialize)]
struct SeedPlace<'a> {
    id: &'a str,
    real: bool,
}

fn validate_seed(catalog: &str) -> Result<(), InitError> {
    let catalog: SeedCatalog<'_> = serde_json::from_str(catalog).map_err(|_| InitError::Catalog)?;
    if catalog.schema_version != 1
        || !is_valid_initial_catalog(catalog.items.iter().map(|place| (place.id, place.real)))
    {
        return Err(InitError::Catalog);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum InitError {
    InvalidUrl,
    Connect,
    Role,
    Provision,
    Migrate,
    Grants,
    Catalog,
    Seed,
}

impl fmt::Display for InitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidUrl => "DATABASE_URL ist keine gültige PostgreSQL-Verbindungs-URL",
            Self::Connect => "Verbindung zu PostgreSQL konnte nicht hergestellt werden",
            Self::Role => "Ungültige PostgreSQL-Rolle für den gewählten Betriebsmodus",
            Self::Provision => "PostgreSQL-Rollen konnten nicht eingerichtet werden",
            Self::Grants => "PostgreSQL-Anwendungsrechte konnten nicht eingerichtet werden",
            Self::Migrate => "PostgreSQL-Migrationen fehlgeschlagen",
            Self::Catalog => {
                "Der eingebettete Ortskatalog muss 25 reale Orte mit eindeutigen IDs enthalten"
            }
            Self::Seed => "Erstbefüllung des Ortskatalogs in PostgreSQL fehlgeschlagen",
        })
    }
}

impl std::error::Error for InitError {}

#[derive(sqlx::FromRow)]
struct PlaceRow {
    id: String,
    name: String,
    categories: Vec<String>,
    district: String,
    subdistrict: String,
    lat: f64,
    lon: f64,
    geometry: Json<Value>,
    source_kind: String,
    source_label: String,
    source_url: String,
    source_feature_id: Option<String>,
    source_retrieved_at: DateTime<Utc>,
    real: bool,
    details: Json<Map<String, Value>>,
}

impl From<PlaceRow> for Place {
    fn from(row: PlaceRow) -> Self {
        Self {
            id: row.id,
            name: row.name,
            categories: row.categories,
            district: row.district,
            subdistrict: row.subdistrict,
            lat: row.lat,
            lon: row.lon,
            geometry: row.geometry.0,
            source: PlaceSource {
                kind: row.source_kind,
                label: row.source_label,
                url: row.source_url,
                feature_id: row.source_feature_id,
                retrieved_at: row.source_retrieved_at,
            },
            real: row.real,
            details: row.details.0,
        }
    }
}

impl PlaceRepository for PostgresPlaces {
    async fn find_all(&self) -> Result<Vec<Place>, PlaceReadError> {
        let query = sqlx::query_as::<_, PlaceRow>(
            r#"SELECT id, name, categories, district, subdistrict, lat, lon, geometry,
                      source_kind, source_label, source_url, source_feature_id,
                      source_retrieved_at, real, details
               FROM places
               ORDER BY id COLLATE "C""#,
        );
        let rows = tokio::time::timeout(DATABASE_TIMEOUT, query.fetch_all(&self.pool))
            .await
            .map_err(|_| PlaceReadError::Unavailable)?
            .map_err(classify_read_error)?;

        Ok(rows.into_iter().map(Place::from).collect())
    }
}

fn classify_read_error(error: sqlx::Error) -> PlaceReadError {
    match error {
        sqlx::Error::Io(_)
        | sqlx::Error::Tls(_)
        | sqlx::Error::PoolClosed
        | sqlx::Error::PoolTimedOut => PlaceReadError::Unavailable,
        sqlx::Error::Database(error)
            if error.code().is_some_and(|code| {
                code.starts_with("08") || matches!(code.as_ref(), "57P01" | "57P02" | "57P03")
            }) =>
        {
            PlaceReadError::Unavailable
        }
        _ => PlaceReadError::ReadFailed,
    }
}

#[cfg(test)]
mod tests;
