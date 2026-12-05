use axum::{
    body::{Body, to_bytes},
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;

use super::router;

const OPENAPI: &str = include_str!("../../../../../doc/current/openapi.yaml");

#[tokio::test]
async fn get_health_matches_openapi() {
    let response = router()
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
    let response = router().oneshot(request).await.unwrap();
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
    let response = router()
        .oneshot(Request::post("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
}

#[tokio::test]
async fn unknown_path_returns_not_found() {
    let response = router()
        .oneshot(Request::get("/unknown").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}
