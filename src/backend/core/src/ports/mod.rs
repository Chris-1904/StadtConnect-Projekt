//! Eingehende Aufrufverträge für Anwendungsfälle und ausgehende Verträge für Dienste.

use std::future::Future;

use crate::domain::Place;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceReadError {
    Unavailable,
    ReadFailed,
}

/// Eingehender Port für den öffentlichen Ortskatalog.
pub trait ListPlaces: Send + Sync {
    fn list_places(&self) -> impl Future<Output = Result<Vec<Place>, PlaceReadError>> + Send;
}

/// Ausgehender Port für den lesenden Zugriff auf gespeicherte Orte.
pub trait PlaceRepository: Send + Sync {
    fn find_all(&self) -> impl Future<Output = Result<Vec<Place>, PlaceReadError>> + Send;
}

pub mod accounts;
pub mod meetups;
pub mod participations;
pub mod time;

pub mod sessions;
