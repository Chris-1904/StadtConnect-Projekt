//! PostgreSQL-Adapter für den Ortskatalog und seine Initialisierung.

use std::{collections::HashSet, fmt, time::Duration};

use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Map, Value};
use sqlx::{PgPool, migrate::Migrator, postgres::PgPoolOptions, types::Json};
use stadtconnect_core::{
    domain::{Place, PlaceSource},
    ports::{PlaceReadError, PlaceRepository},
};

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

pub async fn connect(database_url: &str) -> Result<PgPool, InitError> {
    PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(DATABASE_TIMEOUT)
        .connect(database_url)
        .await
        .map_err(|error| match error {
            sqlx::Error::Configuration(_) => InitError::InvalidUrl,
            _ => InitError::Connect,
        })
}

pub async fn initialize(pool: &PgPool) -> Result<u64, InitError> {
    MIGRATOR.run(pool).await.map_err(|_| InitError::Migrate)?;
    seed_places(pool, CATALOG).await
}

pub async fn is_ready(pool: &PgPool) -> bool {
    let query = sqlx::query("SELECT 1").execute(pool);
    matches!(
        tokio::time::timeout(DATABASE_TIMEOUT, query).await,
        Ok(Ok(_))
    )
}

async fn seed_places(pool: &PgPool, catalog: &str) -> Result<u64, InitError> {
    validate_seed(catalog)?;

    // Ein INSERT macht die Befüllung atomar. Der Primärschlüssel koordiniert parallele Starts.
    sqlx::query(SEED)
        .bind(catalog)
        .execute(pool)
        .await
        .map(|result| result.rows_affected())
        .map_err(|_| InitError::Seed)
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
    let mut ids = HashSet::new();
    if catalog.schema_version != 1
        || catalog.items.len() != 25
        || !catalog
            .items
            .iter()
            .all(|place| place.real && ids.insert(place.id))
    {
        return Err(InitError::Catalog);
    }
    Ok(())
}

#[derive(Debug, PartialEq, Eq)]
pub enum InitError {
    InvalidUrl,
    Connect,
    Migrate,
    Catalog,
    Seed,
}

impl fmt::Display for InitError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidUrl => "DATABASE_URL ist keine gültige PostgreSQL-Verbindungs-URL",
            Self::Connect => "Verbindung zu PostgreSQL konnte nicht hergestellt werden",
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
