//! Fachmodelle und Regeln ohne Abhängigkeit von Anwendung, Ports oder Infrastruktur.

use std::collections::HashSet;

use chrono::{DateTime, Utc};
use serde_json::{Map, Value};

/// Der initiale Katalog besteht aus genau 25 realen Orten mit eindeutigen IDs.
pub fn is_valid_initial_catalog<'a>(
    mut places: impl ExactSizeIterator<Item = (&'a str, bool)>,
) -> bool {
    let mut ids = HashSet::new();
    places.len() == 25 && places.all(|(id, real)| real && ids.insert(id))
}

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

#[cfg(test)]
mod tests;

pub mod accounts;
pub mod meetups;
pub mod participations;

pub mod sessions;
