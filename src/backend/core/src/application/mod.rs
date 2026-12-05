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
mod tests {
    use super::*;

    struct EmptyCatalog;

    impl PlaceRepository for EmptyCatalog {
        async fn find_all(&self) -> Result<Vec<Place>, PlaceReadError> {
            Ok(Vec::new())
        }
    }

    struct UnavailableCatalog;

    impl PlaceRepository for UnavailableCatalog {
        async fn find_all(&self) -> Result<Vec<Place>, PlaceReadError> {
            Err(PlaceReadError::Unavailable)
        }
    }

    #[tokio::test]
    async fn returns_an_empty_catalog() {
        assert!(
            ListCatalogPlaces::new(EmptyCatalog)
                .list_places()
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn propagates_repository_failure() {
        assert_eq!(
            ListCatalogPlaces::new(UnavailableCatalog)
                .list_places()
                .await,
            Err(PlaceReadError::Unavailable)
        );
    }
}
