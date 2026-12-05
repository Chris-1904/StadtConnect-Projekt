use super::is_valid_initial_catalog;

fn place_ids(count: usize) -> Vec<String> {
    (0..count).map(|id| format!("place-{id}")).collect()
}

#[test]
fn initial_catalog_accepts_25_distinct_real_places() {
    let ids = place_ids(25);
    assert!(is_valid_initial_catalog(
        ids.iter().map(|id| (id.as_str(), true))
    ));
}

#[test]
fn initial_catalog_rejects_too_few_or_too_many_places() {
    for count in [0, 24, 26] {
        let ids = place_ids(count);
        assert!(!is_valid_initial_catalog(
            ids.iter().map(|id| (id.as_str(), true))
        ));
    }
}

#[test]
fn initial_catalog_rejects_duplicate_ids() {
    let mut ids = place_ids(25);
    ids[24] = ids[0].clone();
    assert!(!is_valid_initial_catalog(
        ids.iter().map(|id| (id.as_str(), true))
    ));
}

#[test]
fn initial_catalog_rejects_demo_places() {
    let ids = place_ids(25);
    assert!(!is_valid_initial_catalog(
        ids.iter()
            .enumerate()
            .map(|(index, id)| (id.as_str(), index != 24))
    ));
}
