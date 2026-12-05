use serde_json::{Map, json};

use super::*;
use crate::domain::PlaceSource;

struct Catalog(fn() -> Result<Vec<Place>, PlaceReadError>);

impl PlaceRepository for Catalog {
    async fn find_all(&self) -> Result<Vec<Place>, PlaceReadError> {
        (self.0)()
    }
}

fn sample_places() -> Vec<Place> {
    let place = |id: &str, feature_id: Option<String>| Place {
        id: id.into(),
        name: format!("Testort {id}"),
        categories: vec!["Basketballplätze".into()],
        district: "Neckarau".into(),
        subdistrict: "Almenhof".into(),
        lat: 49.45,
        lon: 8.48,
        geometry: json!({"type": "Point", "coordinates": [8.48, 49.45]}),
        source: PlaceSource {
            kind: "fixture".into(),
            label: "Testquelle".into(),
            url: "https://example.test/places".into(),
            feature_id,
            retrieved_at: "2026-01-01T00:00:00Z".parse().unwrap(),
        },
        real: true,
        details: Map::from_iter([("address".into(), json!(""))]),
    };

    vec![place("b", Some("123".into())), place("a", None)]
}

#[tokio::test]
async fn returns_an_empty_catalog() {
    assert_eq!(
        ListCatalogPlaces::new(Catalog(|| Ok(Vec::new())))
            .list_places()
            .await,
        Ok(Vec::new())
    );
}

#[tokio::test]
async fn preserves_catalog_entries_and_order() {
    assert_eq!(
        ListCatalogPlaces::new(Catalog(|| Ok(sample_places())))
            .list_places()
            .await,
        Ok(sample_places())
    );
}

#[tokio::test]
async fn propagates_repository_failure() {
    for (repository, error) in [
        (
            Catalog(|| Err(PlaceReadError::Unavailable)),
            PlaceReadError::Unavailable,
        ),
        (
            Catalog(|| Err(PlaceReadError::ReadFailed)),
            PlaceReadError::ReadFailed,
        ),
    ] {
        assert_eq!(
            ListCatalogPlaces::new(repository).list_places().await,
            Err(error)
        );
    }
}
