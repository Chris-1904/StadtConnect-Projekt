//! Anwendungsfälle, die Fachregeln ausführen und über ausgehende Ports auf Dienste zugreifen.

use crate::{
    domain::Place,
    ports::{ListPlaces, PlaceReadError, PlaceRepository},
};

pub struct ListCatalogPlaces<R> {
    repository: R,
}

impl<R: PlaceRepository> ListCatalogPlaces<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }
}

impl<R: PlaceRepository> ListPlaces for ListCatalogPlaces<R> {
    async fn list_places(&self) -> Result<Vec<Place>, PlaceReadError> {
        self.repository.find_all().await
    }
}

#[cfg(test)]
mod tests;

pub mod accounts;
pub mod meetups;
pub mod participations;

pub mod sessions;
