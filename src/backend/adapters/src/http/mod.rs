//! Eingehender HTTP-Adapter mit Axum.

use std::{io, sync::Arc};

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
    ports::{ListPlaces, PlaceReadError},
};
use tokio::net::TcpListener;

pub async fn serve(listener: TcpListener, use_case: impl ListPlaces + 'static) -> io::Result<()> {
    axum::serve(listener, router(use_case)).await
}

pub fn router<L: ListPlaces + 'static>(use_case: L) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/places", get(places::<L>))
        .with_state(Arc::new(use_case))
}

async fn health() -> Json<Value> {
    Json(json!({ "status": "ok" }))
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
