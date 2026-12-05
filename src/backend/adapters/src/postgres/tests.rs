use std::{
    env,
    str::FromStr,
    time::{SystemTime, UNIX_EPOCH},
};

use axum::{
    Router,
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use serde_json::json;
use sqlx::postgres::PgConnectOptions;
use stadtconnect_core::application::ListCatalogPlaces;
use tower::ServiceExt;

use super::*;
use crate::http;

#[test]
fn seed_requires_25_distinct_real_places_and_the_expected_schema_version() {
    assert_eq!(validate_seed(CATALOG), Ok(()));
    let original: Value = serde_json::from_str(CATALOG).unwrap();
    let mut invalid = original.clone();
    invalid["items"][0]["id"] = invalid["items"][1]["id"].clone();
    assert_eq!(validate_seed(&invalid.to_string()), Err(InitError::Catalog));
    let mut invalid = original.clone();
    invalid["items"][0]["real"] = json!(false);
    assert_eq!(validate_seed(&invalid.to_string()), Err(InitError::Catalog));
    let mut invalid = original.clone();
    invalid["items"].as_array_mut().unwrap().pop();
    assert_eq!(validate_seed(&invalid.to_string()), Err(InitError::Catalog));
    let mut invalid = original;
    invalid["schemaVersion"] = json!(2);
    assert_eq!(validate_seed(&invalid.to_string()), Err(InitError::Catalog));
}

async fn get_places(app: &Router, status: StatusCode) -> Value {
    let response = app
        .clone()
        .oneshot(Request::get("/api/places").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), status);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    let body = to_bytes(response.into_body(), 500_000).await.unwrap();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
#[ignore = "benötigt eine isolierte PostgreSQL-Testinstanz und STADTCONNECT_TEST_DATABASE_URL"]
async fn postgres_migration_seed_and_places_api() {
    let url = env::var("STADTCONNECT_TEST_DATABASE_URL")
        .expect("STADTCONNECT_TEST_DATABASE_URL für die isolierte Instanz setzen");
    let admin = connect(&url).await.unwrap();
    let schema = format!(
        "phase02_{}_{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    );
    sqlx::query(&format!("CREATE SCHEMA {schema}"))
        .execute(&admin)
        .await
        .unwrap();
    let options = PgConnectOptions::from_str(&url)
        .expect("gültige Test-URL")
        .options([("search_path", schema.as_str())]);
    let pool = PgPoolOptions::new().connect_with(options).await.unwrap();
    let readiness_pool = pool.clone();
    let app = http::router(
        ListCatalogPlaces::new(PostgresPlaces::new(pool.clone())),
        move || {
            let pool = readiness_pool.clone();
            async move { is_ready(&pool).await }
        },
    );

    assert_eq!(
        get_places(&app, StatusCode::INTERNAL_SERVER_ERROR).await,
        json!({"error": "places_read_failed"})
    );
    MIGRATOR.run(&pool).await.unwrap();
    let mut invalid: Value = serde_json::from_str(CATALOG).unwrap();
    invalid["items"][0]["lat"] = json!(91);
    assert_eq!(
        seed_places(&pool, &invalid.to_string()).await,
        Err(InitError::Seed)
    );
    assert_eq!(get_places(&app, StatusCode::OK).await, json!([]));

    let (first, second) = tokio::join!(initialize(&pool), initialize(&pool));
    let mut insert_counts = [first.unwrap(), second.unwrap()];
    insert_counts.sort_unstable();
    assert_eq!(insert_counts, [0, 25]);
    assert_eq!(initialize(&pool).await.unwrap(), 0);

    let migrations: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(migrations, [(1, true)]);
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = current_schema() ORDER BY tablename"
    ).fetch_all(&pool).await.unwrap();
    assert_eq!(tables, ["_sqlx_migrations", "places"]);

    let counts: Vec<(String, i64)> =
        sqlx::query_as("SELECT district, count(*) FROM places GROUP BY district ORDER BY district")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        counts,
        [
            ("Lindenhof".into(), 7),
            ("Neckarau".into(), 10),
            ("Rheinau".into(), 8)
        ]
    );
    let unique: (i64, i64) = sqlx::query_as("SELECT count(*), count(DISTINCT id) FROM places")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(unique, (25, 25));

    let mut catalog: Value = serde_json::from_str(CATALOG).unwrap();
    let expected = catalog["items"].as_array_mut().unwrap();
    expected.sort_by(|left, right| left["id"].as_str().cmp(&right["id"].as_str()));
    let payload = get_places(&app, StatusCode::OK).await;
    let actual = payload.as_array().unwrap();
    assert_eq!(actual.len(), 25);
    assert_place_contract(actual);
    for (actual, expected) in actual.iter().zip(expected.iter()) {
        let actual = actual.as_object().unwrap();
        let expected = expected.as_object().unwrap();
        assert_eq!(
            actual.keys().collect::<Vec<_>>(),
            expected.keys().collect::<Vec<_>>()
        );
        for (field, value) in expected {
            assert_eq!(&actual[field], value, "Ort {} Feld {field}", expected["id"]);
        }
    }

    // Eine Änderung im Testschema erreicht die API; ein Neuimport füllt die fehlende ID auf.
    sqlx::query("DELETE FROM places WHERE id = $1")
        .bind("ma_library_neckarau")
        .execute(&pool)
        .await
        .unwrap();
    let payload = get_places(&app, StatusCode::OK).await;
    assert_eq!(payload.as_array().unwrap().len(), 24);
    assert_eq!(initialize(&pool).await.unwrap(), 1);
    assert_eq!(get_places(&app, StatusCode::OK).await, json!(expected));
    assert_eq!(initialize(&pool).await.unwrap(), 0);

    assert_eq!(readiness_status(&app).await, StatusCode::OK);
    pool.close().await;
    assert_eq!(
        readiness_status(&app).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(
        get_places(&app, StatusCode::SERVICE_UNAVAILABLE).await,
        json!({"error": "places_unavailable"})
    );
    assert_eq!(
        app.oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status(),
        StatusCode::OK
    );
    sqlx::query(&format!("DROP SCHEMA {schema} CASCADE"))
        .execute(&admin)
        .await
        .unwrap();
}

async fn readiness_status(app: &Router) -> StatusCode {
    app.clone()
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

fn assert_place_contract(places: &[Value]) {
    const OPENAPI: &str = include_str!("../../../../../doc/current/openapi.yaml");
    let spec: Value = yaml_serde::from_str(OPENAPI).unwrap();
    let schema = &spec["components"]["schemas"]["Place"];
    let properties = schema["properties"].as_object().unwrap();
    assert_eq!(schema["type"], "object");

    for place in places {
        for field in schema["required"].as_array().unwrap() {
            assert!(
                place.get(field.as_str().unwrap()).is_some(),
                "{field} fehlt"
            );
        }
        for (field, value) in place.as_object().unwrap() {
            let definition = &properties[field];
            if definition.get("$ref").is_some() {
                assert!(value.is_object(), "{field} ist kein Objekt");
                continue;
            }
            match definition["type"].as_str().unwrap() {
                "string" => assert!(value.is_string(), "{field} ist kein Text"),
                "boolean" => assert!(value.is_boolean(), "{field} ist kein boolescher Wert"),
                "number" => assert!(value.is_number(), "{field} ist keine Zahl"),
                "object" => assert!(value.is_object(), "{field} ist kein Objekt"),
                "array" => assert!(value.is_array(), "{field} ist keine Liste"),
                kind => panic!("Unerwarteter Typ {kind} für {field}"),
            }
            if let Some(expected) = definition.get("const") {
                assert_eq!(value, expected, "{field}");
            }
        }
    }
}
