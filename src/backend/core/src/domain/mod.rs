//! Fachmodelle und Regeln ohne Abhängigkeit von Anwendung, Ports oder Infrastruktur.

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

#[derive(Debug, PartialEq)]
pub struct Place {
    pub id: String,
    pub name: String,
    pub categories: Vec<String>,
    pub district: String,
    pub subdistrict: String,
    pub lat: f64,
    pub lon: f64,
    pub geometry: Value,
    pub source: PlaceSource,
    pub real: bool,
    /// Quellenabhängige Ortsattribute mit den ursprünglichen Leer- und Fehlwerten.
    pub details: Map<String, Value>,
}

#[derive(Debug, PartialEq)]
pub struct PlaceSource {
    pub kind: String,
    pub label: String,
    pub url: String,
    pub feature_id: Option<String>,
    pub retrieved_at: DateTime<Utc>,
}
