use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use stadtconnect_core::{
    domain::Place,
    ports::{ListPlaces, PlaceReadError},
};
use tower::ServiceExt;

const OPENAPI: &str = include_str!("../../../../../doc/current/openapi.yaml");

struct Catalog(Result<(), PlaceReadError>);

impl ListPlaces for Catalog {
    async fn list_places(&self) -> Result<Vec<Place>, PlaceReadError> {
        self.0.map(|()| Vec::new())
    }
}

fn router(catalog: Catalog) -> axum::Router {
    super::router(catalog, || async { false })
}

#[tokio::test]
async fn get_health_matches_openapi() {
    let response = router(Catalog(Ok(())))
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");

    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    let payload: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(payload, json!({ "status": "ok" }));

    let spec: Value = yaml_serde::from_str(OPENAPI).unwrap();
    let schema = &spec["paths"]["/health"]["get"]["responses"]["200"]["content"]["application/json"]
        ["schema"];
    assert_eq!(schema["type"], "object");
    assert_eq!(schema["required"], json!(["status"]));
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(schema["properties"]["status"]["type"], "string");
    assert_eq!(schema["properties"]["status"]["const"], payload["status"]);
}

#[tokio::test]
async fn head_health_matches_openapi_and_has_no_body() {
    let request = Request::builder()
        .method(Method::HEAD)
        .uri("/health")
        .body(Body::empty())
        .unwrap();
    let response = router(Catalog(Ok(()))).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    assert!(
        to_bytes(response.into_body(), 1024)
            .await
            .unwrap()
            .is_empty()
    );

    let spec: Value = yaml_serde::from_str(OPENAPI).unwrap();
    let documented_response = &spec["paths"]["/health"]["head"]["responses"]["200"];
    assert!(documented_response["description"].is_string());
    assert!(documented_response.get("content").is_none());
}

#[tokio::test]
async fn post_health_is_rejected() {
    let response = router(Catalog(Ok(())))
        .oneshot(Request::post("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn get_and_head_readiness_match_openapi() {
    let spec: Value = yaml_serde::from_str(OPENAPI).unwrap();
    let path = &spec["paths"]["/ready"];

    for (ready, status, code, message) in [
        (true, StatusCode::OK, "200", "ready"),
        (false, StatusCode::SERVICE_UNAVAILABLE, "503", "not_ready"),
    ] {
        let app = super::router(Catalog(Ok(())), move || async move { ready });
        let response = app
            .clone()
            .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        let body = to_bytes(response.into_body(), 1024).await.unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&body).unwrap(),
            json!({"status": message})
        );
        let schema = &path["get"]["responses"][code]["content"]["application/json"]["schema"];
        assert_eq!(schema["required"], json!(["status"]));
        assert_eq!(schema["properties"]["status"]["const"], message);

        let response = app
            .oneshot(Request::head("/ready").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        assert!(
            to_bytes(response.into_body(), 1024)
                .await
                .unwrap()
                .is_empty()
        );
        assert!(path["head"]["responses"][code]["description"].is_string());
    }
}

#[tokio::test]
async fn unknown_path_returns_not_found() {
    let response = router(Catalog(Ok(())))
        .oneshot(Request::get("/unknown").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn empty_catalog_is_a_json_array_as_documented() {
    let response = router(Catalog(Ok(())))
        .oneshot(Request::get("/api/places").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
    let body = to_bytes(response.into_body(), 1024).await.unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), json!([]));

    let spec: Value = yaml_serde::from_str(OPENAPI).unwrap();
    let schema = &spec["paths"]["/api/places"]["get"]["responses"]["200"]["content"]["application/json"]
        ["schema"];
    assert_eq!(schema["type"], "array");
    assert_eq!(schema["items"]["$ref"], "#/components/schemas/Place");
}

#[tokio::test]
async fn place_errors_and_head_match_openapi() {
    let spec: Value = yaml_serde::from_str(OPENAPI).unwrap();
    let cases = [
        (Ok(()), StatusCode::OK, "200", None),
        (
            Err(PlaceReadError::Unavailable),
            StatusCode::SERVICE_UNAVAILABLE,
            "503",
            Some("places_unavailable"),
        ),
        (
            Err(PlaceReadError::ReadFailed),
            StatusCode::INTERNAL_SERVER_ERROR,
            "500",
            Some("places_read_failed"),
        ),
    ];

    for (outcome, status, code, error) in cases {
        let app = router(Catalog(outcome));
        let response = app
            .clone()
            .oneshot(Request::get("/api/places").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        if let Some(error) = error {
            let body = to_bytes(response.into_body(), 1024).await.unwrap();
            let payload: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!(payload, json!({ "error": error }));
            let schema = &spec["paths"]["/api/places"]["get"]["responses"][code]["content"]["application/json"]
                ["schema"];
            assert_eq!(schema["required"], json!(["error"]));
            assert_eq!(schema["properties"]["error"]["const"], payload["error"]);
        }

        let response = app
            .oneshot(Request::head("/api/places").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), status);
        assert_eq!(response.headers()[header::CONTENT_TYPE], "application/json");
        assert!(
            to_bytes(response.into_body(), 1024)
                .await
                .unwrap()
                .is_empty()
        );
        let documented = &spec["paths"]["/api/places"]["head"]["responses"][code];
        assert!(documented["description"].is_string());
        assert!(documented.get("content").is_none());
    }
}

#[tokio::test]
async fn post_places_is_rejected() {
    let response = router(Catalog(Ok(())))
        .oneshot(Request::post("/api/places").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}
