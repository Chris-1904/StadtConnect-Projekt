use std::sync::Mutex;

use axum::{
    body::Body,
    http::{Method, Request},
};
use stadtconnect_core::{
    application::ListCatalogPlaces,
    domain::{
        Place,
        accounts::{DisplayName, RegisteredAccount, UserId},
    },
    ports::{PlaceReadError, PlaceRepository},
};
use tower::ServiceExt;
use uuid::Uuid;

use super::*;

struct EmptyCatalog;
impl PlaceRepository for EmptyCatalog {
    async fn find_all(&self) -> Result<Vec<Place>, PlaceReadError> {
        Ok(Vec::new())
    }
}

#[derive(Default)]
struct FakeState {
    clients: Mutex<Vec<IpAddr>>,
    calls: Mutex<usize>,
}

#[derive(Clone, Default)]
struct Fake(Arc<FakeState>);

impl RegisterAccount for Fake {
    async fn admit_client(&self, source: IpAddr) -> Result<(), RegistrationError> {
        self.0.clients.lock().unwrap().push(source);
        if source == "192.0.2.9".parse::<IpAddr>().unwrap() {
            return Err(RegistrationError::RateLimited { retry_after: 21 });
        }
        Ok(())
    }

    async fn register(
        &self,
        input: RegistrationInput,
    ) -> Result<RegisteredAccount, RegistrationError> {
        *self.0.calls.lock().unwrap() += 1;
        assert_eq!(input.password.as_str(), "  unicode 🐈 é password  ");
        match input.display_name.as_str() {
            "conflict" => Err(RegistrationError::Conflict),
            "unavailable" => Err(RegistrationError::Unavailable),
            "internal" => Err(RegistrationError::Internal),
            _ => Ok(RegisteredAccount {
                id: UserId::from_uuid(Uuid::new_v4()),
                display_name: DisplayName::parse(&input.display_name).unwrap(),
                created_at: "2026-03-01T10:00:00Z".parse().unwrap(),
            }),
        }
    }
}

const ORIGIN: &str = "http://127.0.0.1:8000";
const PATH: &str = "/api/auth/register";

fn fake_app(fake: Fake, proxy_key: Option<&str>) -> Router {
    super::super::router_with_registration(
        ListCatalogPlaces::new(EmptyCatalog),
        || async { true },
        fake,
        RegistrationHttpConfig::new(
            ORIGIN.into(),
            proxy_key.map(|key| Zeroizing::new(key.into())),
        ),
    )
}

fn payload(name: &str) -> String {
    json!({
        "displayName": name,
        "email": " ExAmPLe@Stud.TH-Mannheim.DE ",
        "birthDate": "2000-02-29",
        "password": "  unicode 🐈 é password  "
    })
    .to_string()
}

fn base(method: Method, path: &str) -> axum::http::request::Builder {
    Request::builder()
        .method(method)
        .uri(path)
        .header("origin", ORIGIN)
        .header(INTENT_HEADER, "same-origin")
        .header("content-type", "application/json")
        .header("x-request-id", "untrusted-client-identifier")
        .extension(ConnectInfo(
            "127.0.0.1:31234".parse::<SocketAddr>().unwrap(),
        ))
}

async fn check(
    app: &Router,
    request: Request<Body>,
    status: u16,
    code: Option<&str>,
) -> (HeaderMap, Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status().as_u16(), status);
    let (parts, body) = response.into_parts();
    assert_eq!(parts.headers[header::CACHE_CONTROL], "no-store");
    assert!(!parts.headers.contains_key(header::SET_COOKIE));
    assert_eq!(
        parts.headers[header::CONTENT_TYPE],
        if code.is_some() {
            "application/problem+json"
        } else {
            "application/json"
        }
    );
    let request_id = parts.headers["x-request-id"].to_str().unwrap();
    assert_eq!(Uuid::parse_str(request_id).unwrap().get_version_num(), 4);
    let body = to_bytes(body, MAX_BODY_BYTES).await.unwrap();
    let body: Value = serde_json::from_slice(&body).unwrap();
    if let Some(code) = code {
        assert_eq!(body["requestId"], request_id);
        assert_eq!(body["code"], code);
        assert_eq!(body["status"], status);
        assert_eq!(
            body["type"],
            format!(
                "urn:stadtconnect:problem:{}",
                code.to_ascii_lowercase().replace('_', "-")
            )
        );
        assert!(body["title"].is_string());
    }
    for value in [
        "Stud.TH-Mannheim.DE",
        "2000-02-29",
        "unicode 🐈",
        "untrusted-client-identifier",
        "$argon2id$",
    ] {
        assert!(!body.to_string().contains(value));
    }
    (parts.headers, body)
}

#[tokio::test]
async fn implements_registration_contract_and_private_errors() {
    let app = fake_app(Fake::default(), None);
    let spec: Value =
        yaml_serde::from_str(include_str!("../../../../../../doc/current/openapi.yaml")).unwrap();
    let post = &spec["paths"][PATH]["post"];
    assert_eq!(post["operationId"], "registerAccount");
    assert_eq!(
        post["responses"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        [
            "201", "400", "403", "409", "413", "415", "429", "500", "503"
        ],
    );
    let (headers, body) = check(
        &app,
        base(Method::POST, PATH)
            .body(Body::from(payload(" Unicode 🐈 ")))
            .unwrap(),
        201,
        None,
    )
    .await;
    let schema = &spec["components"]["schemas"]["RegisteredAccount"];
    assert_eq!(schema["additionalProperties"], false);
    assert_eq!(
        body.as_object().unwrap().len(),
        schema["required"].as_array().unwrap().len()
    );
    for key in schema["required"].as_array().unwrap() {
        assert!(body[key.as_str().unwrap()].is_string());
    }
    assert_eq!(body["displayName"], "Unicode 🐈");
    assert_eq!(body["createdAt"], "2026-03-01T10:00:00.000000Z");
    assert!(!headers.contains_key(header::LOCATION));

    for (name, status, code) in [
        ("conflict", 409, "EMAIL_ALREADY_REGISTERED"),
        ("unavailable", 503, "SERVICE_UNAVAILABLE"),
        ("internal", 500, "INTERNAL_ERROR"),
    ] {
        check(
            &app,
            base(Method::POST, PATH)
                .body(Body::from(payload(name)))
                .unwrap(),
            status,
            Some(code),
        )
        .await;
        let reference = post["responses"][status.to_string()]["$ref"]
            .as_str()
            .unwrap();
        let response = &spec["components"]["responses"][reference.rsplit('/').next().unwrap()];
        let body_schema = &response["content"]["application/problem+json"]["schema"];
        assert_eq!(body_schema["properties"]["status"]["const"], status);
        assert_eq!(body_schema["properties"]["code"]["enum"][0], code);
    }

    let (headers, _) = check(
        &app,
        base(Method::OPTIONS, PATH).body(Body::empty()).unwrap(),
        405,
        Some("METHOD_NOT_ALLOWED"),
    )
    .await;
    assert_eq!(headers[header::ALLOW], "POST");
    assert!(!headers.contains_key(header::ACCESS_CONTROL_ALLOW_ORIGIN));
    check(
        &app,
        base(Method::POST, "/api/auth/login")
            .body(Body::empty())
            .unwrap(),
        404,
        Some("NOT_FOUND"),
    )
    .await;
}

#[tokio::test]
async fn rejects_csrf_before_reserving_quota() {
    let fake = Fake::default();
    let app = fake_app(fake.clone(), None);
    for (header, replacement) in [
        ("origin", None),
        ("origin", Some("null")),
        ("origin", Some("https://127.0.0.1:8000")),
        ("origin", Some("http://127.0.0.1:8001")),
        ("origin", Some("http://x.localhost:8000")),
        ("origin", Some("http://external.invalid")),
        (INTENT_HEADER, None),
        (INTENT_HEADER, Some("other")),
        ("sec-fetch-site", Some("cross-site")),
        ("sec-fetch-site", Some("same-site")),
    ] {
        let mut request = base(Method::POST, PATH)
            .body(Body::from(payload("test")))
            .unwrap();
        request.headers_mut().remove(header);
        if let Some(value) = replacement {
            request
                .headers_mut()
                .insert(header, HeaderValue::from_static(value));
        }
        check(&app, request, 403, Some("CSRF_REJECTED")).await;
    }
    for (header, value) in [("origin", ORIGIN), (INTENT_HEADER, "same-origin")] {
        let request = base(Method::POST, PATH)
            .header(header, value)
            .body(Body::from(payload("test")))
            .unwrap();
        check(&app, request, 403, Some("CSRF_REJECTED")).await;
    }
    let request = base(Method::POST, PATH)
        .header("sec-fetch-site", "same-origin")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(payload("test")))
        .unwrap();
    check(&app, request, 403, Some("CSRF_REJECTED")).await;
    assert!(fake.0.clients.lock().unwrap().is_empty());
    assert_eq!(*fake.0.calls.lock().unwrap(), 0);
}

#[tokio::test]
async fn rejects_large_non_json_or_structurally_invalid_requests() {
    let fake = Fake::default();
    let app = fake_app(fake.clone(), None);
    for text in [
        "",
        "{broken",
        "[]",
        "true",
        r#"{"additional":"value"}"#,
        r#"{"email":null,"email":"duplicate@stud.th-mannheim.de"}"#,
    ] {
        check(
            &app,
            base(Method::POST, PATH).body(Body::from(text)).unwrap(),
            400,
            Some("MALFORMED_REQUEST"),
        )
        .await;
    }
    let (_, body) = check(
        &app,
        base(Method::POST, PATH).body(Body::from("{}")).unwrap(),
        400,
        Some("VALIDATION_FAILED"),
    )
    .await;
    assert_eq!(body["errors"][0]["field"], "/displayName");
    assert_eq!(body["errors"][0]["code"], "REQUIRED");
    let (_, body) = check(
        &app,
        base(Method::POST, PATH)
            .body(Body::from(r#"{"displayName":42}"#))
            .unwrap(),
        400,
        Some("VALIDATION_FAILED"),
    )
    .await;
    assert_eq!(body["errors"][0]["code"], "INVALID_FORMAT");

    let mut request = base(Method::POST, PATH)
        .body(Body::from(payload("test")))
        .unwrap();
    request.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/x-www-form-urlencoded"),
    );
    check(&app, request, 415, Some("UNSUPPORTED_MEDIA_TYPE")).await;
    check(
        &app,
        base(Method::POST, "/api/auth/register?email=private")
            .body(Body::from(payload("test")))
            .unwrap(),
        400,
        Some("MALFORMED_REQUEST"),
    )
    .await;

    let oversized = " ".repeat(MAX_BODY_BYTES + 1);
    check(
        &app,
        base(Method::POST, PATH)
            .header(header::CONTENT_LENGTH, oversized.len())
            .body(Body::empty())
            .unwrap(),
        413,
        Some("PAYLOAD_TOO_LARGE"),
    )
    .await;
    check(
        &app,
        base(Method::POST, PATH)
            .body(Body::from(oversized))
            .unwrap(),
        413,
        Some("PAYLOAD_TOO_LARGE"),
    )
    .await;
    let mut exact = payload("test");
    exact.push_str(&" ".repeat(MAX_BODY_BYTES - exact.len()));
    check(
        &app,
        base(Method::POST, PATH).body(Body::from(exact)).unwrap(),
        201,
        None,
    )
    .await;
    assert_eq!(*fake.0.calls.lock().unwrap(), 1);
}

#[tokio::test]
async fn trusts_forwarded_ip_only_after_proxy_authentication_and_sets_retry_after() {
    let fake = Fake::default();
    let key = "a".repeat(64);
    let app = fake_app(fake.clone(), Some(&key));
    for provided in [None, Some("fake")] {
        let mut request = base(Method::POST, PATH)
            .header(SOURCE_HEADER, "192.0.2.9")
            .body(Body::from(payload("test")))
            .unwrap();
        if let Some(provided) = provided {
            request
                .headers_mut()
                .insert(PROXY_HEADER, HeaderValue::from_static(provided));
        }
        check(&app, request, 201, None).await;
    }
    let (headers, _) = check(
        &app,
        base(Method::POST, PATH)
            .header(PROXY_HEADER, &key)
            .header(SOURCE_HEADER, "192.0.2.9")
            .body(Body::from(payload("test")))
            .unwrap(),
        429,
        Some("RATE_LIMITED"),
    )
    .await;
    assert_eq!(headers[header::RETRY_AFTER], "21");
    check(
        &app,
        base(Method::POST, PATH)
            .header(PROXY_HEADER, &key)
            .header(SOURCE_HEADER, "192.0.2.9, 127.0.0.1")
            .body(Body::from(payload("test")))
            .unwrap(),
        503,
        Some("SERVICE_UNAVAILABLE"),
    )
    .await;
    let mut nonlocal = base(Method::POST, PATH)
        .body(Body::from(payload("test")))
        .unwrap();
    nonlocal.extensions_mut().insert(ConnectInfo(
        "192.0.2.192:1000".parse::<SocketAddr>().unwrap(),
    ));
    check(&app, nonlocal, 503, Some("SERVICE_UNAVAILABLE")).await;
    let mut no_peer = base(Method::POST, PATH)
        .body(Body::from(payload("test")))
        .unwrap();
    no_peer.extensions_mut().clear();
    check(&app, no_peer, 503, Some("SERVICE_UNAVAILABLE")).await;
    assert_eq!(
        *fake.0.clients.lock().unwrap(),
        ["127.0.0.1", "127.0.0.1", "192.0.2.9"].map(|ip| ip.parse::<IpAddr>().unwrap())
    );
}
