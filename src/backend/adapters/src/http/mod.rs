//! Eingehender HTTP-Adapter mit Axum.

use std::{future::Future, io, net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    extract::State,
    http::StatusCode,
    response::{IntoResponse, Response},
    routing::get,
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Map, Value, json};
use stadtconnect_core::{
    domain::Place,
    ports::{ListPlaces, PlaceReadError, accounts::RegisterAccount, sessions::ManageSessions},
};
use tokio::net::TcpListener;

mod observability;
mod registration;
mod sessions;
pub use observability::REQUEST_LOG_TARGET;
pub use registration::RegistrationHttpConfig;
pub use sessions::{AuthenticatedBearer, BearerState, CookieProfile};

pub async fn serve(listener: TcpListener, app: Router) -> io::Result<()> {
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await
}

pub fn router<L, P, F>(use_case: L, database_is_ready: P) -> Router
where
    L: ListPlaces + 'static,
    P: Fn() -> F + Clone + Send + Sync + 'static,
    F: Future<Output = bool> + Send,
{
    observability::instrument(routes(use_case, database_is_ready))
}

pub fn router_with_registration<L, P, F, R>(
    places: L,
    database_is_ready: P,
    registration: R,
    config: RegistrationHttpConfig,
) -> Router
where
    L: ListPlaces + 'static,
    P: Fn() -> F + Clone + Send + Sync + 'static,
    F: Future<Output = bool> + Send,
    R: RegisterAccount + 'static,
{
    observability::instrument(
        routes(places, database_is_ready).merge(registration::routes(registration, config)),
    )
}

pub fn router_with_auth<L, P, F, R, A>(
    places: L,
    database_is_ready: P,
    registration: R,
    sessions: A,
    config: RegistrationHttpConfig,
    cookies: CookieProfile,
    host: String,
) -> Router
where
    L: ListPlaces + 'static,
    P: Fn() -> F + Clone + Send + Sync + 'static,
    F: Future<Output = bool> + Send,
    R: RegisterAccount + 'static,
    A: ManageSessions + 'static,
{
    observability::instrument(
        routes(places, database_is_ready)
            .merge(registration::routes(registration, config.clone()))
            .merge(sessions::routes(sessions, config, cookies, host)),
    )
}

fn routes<L, P, F>(use_case: L, database_is_ready: P) -> Router
where
    L: ListPlaces + 'static,
    P: Fn() -> F + Clone + Send + Sync + 'static,
    F: Future<Output = bool> + Send,
{
    Router::new()
        .route("/health", get(health))
        .route(
            "/ready",
            get(move || async move { readiness(database_is_ready().await) }),
        )
        .route("/api/places", get(places::<L>))
        .with_state(Arc::new(use_case))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

fn readiness(database_is_ready: bool) -> (StatusCode, Json<Value>) {
    if database_is_ready {
        (StatusCode::OK, Json(json!({ "status": "ready" })))
    } else {
        (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "status": "not_ready" })),
        )
    }
}

async fn places<L: ListPlaces>(State(use_case): State<Arc<L>>) -> Response {
    match use_case.list_places().await {
        Ok(places) => Json(
            places
                .into_iter()
                .map(PlaceResponse::from)
                .collect::<Vec<_>>(),
        )
        .into_response(),
        Err(PlaceReadError::Unavailable) => (
            StatusCode::SERVICE_UNAVAILABLE,
            Json(json!({ "error": "places_unavailable" })),
        )
            .into_response(),
        Err(PlaceReadError::ReadFailed) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(json!({ "error": "places_read_failed" })),
        )
            .into_response(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlaceResponse {
    id: String,
    name: String,
    categories: Vec<String>,
    district: String,
    subdistrict: String,
    lat: f64,
    lon: f64,
    geometry: Value,
    source_kind: String,
    source_label: String,
    source_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_feature_id: Option<String>,
    source_retrieved_at: DateTime<Utc>,
    real: bool,
    #[serde(flatten)]
    details: Map<String, Value>,
}

impl From<Place> for PlaceResponse {
    fn from(place: Place) -> Self {
        Self {
            id: place.id,
            name: place.name,
            categories: place.categories,
            district: place.district,
            subdistrict: place.subdistrict,
            lat: place.lat,
            lon: place.lon,
            geometry: place.geometry,
            source_kind: place.source.kind,
            source_label: place.source.label,
            source_url: place.source.url,
            source_feature_id: place.source.feature_id,
            source_retrieved_at: place.source.retrieved_at,
            real: place.real,
            details: place.details,
        }
    }
}

#[cfg(test)]
mod tests;
