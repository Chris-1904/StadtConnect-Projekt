use axum::{
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::Request as HttpRequest,
};
use stadtconnect_core::domain::{
    accounts::{DisplayName, UserId},
    sessions::{BearerDigest, LoginGrant, Session, SessionAccount, bearer_end, session_end},
};
use tower::ServiceExt;
use uuid::Uuid;

use super::*;

struct Stub;

impl AuthenticateBearer for Stub {
    async fn authenticate(&self, bearer: &str) -> Result<Authenticated, AuthError> {
        (bearer == "bearer")
            .then(|| {
                Authenticated::new(
                    UserId::from_uuid(Uuid::nil()),
                    Uuid::nil(),
                    BearerDigest([0; 32]),
                )
            })
            .ok_or(AuthError::InvalidBearer)
    }
}

fn grant() -> SessionGrant {
    let now = "2026-03-29T01:00:00Z".parse().unwrap();
    SessionGrant {
        session: Session {
            id: Uuid::nil(),
            account: SessionAccount {
                id: UserId::from_uuid(Uuid::nil()),
                display_name: DisplayName::parse("Probe").unwrap(),
            },
            expires_at: session_end(now),
            bearer_expires_at: bearer_end(now, session_end(now)),
        },
        bearer: Zeroizing::new("AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA".into()),
    }
}

impl ManageSessions for Stub {
    async fn admit_login(&self, _: IpAddr) -> Result<(), AuthError> {
        Ok(())
    }
    async fn admit_restore(&self, _: IpAddr) -> Result<(), AuthError> {
        Ok(())
    }

    async fn login(&self, input: LoginInput) -> Result<LoginGrant, AuthError> {
        match input.email.as_str() {
            "limit" => Err(AuthError::SessionLimit),
            "busy" => Err(AuthError::Unavailable),
            "internal" => Err(AuthError::Internal),
            "rate" => Err(AuthError::RateLimited(900)),
            "wrong" | "unknown" => Err(AuthError::Credentials),
            _ => Ok(LoginGrant {
                access: grant(),
                restore: Zeroizing::new("restore".into()),
            }),
        }
    }

    async fn restore(&self, secret: &str) -> Result<SessionGrant, AuthError> {
        match secret {
            "restore" => Ok(grant()),
            "limit" => Err(AuthError::TokenLimit(1)),
            _ => Err(AuthError::NotRestorable),
        }
    }

    async fn logout(&self, _: Authenticated) -> Result<(), AuthError> {
        Ok(())
    }
}

const LOGIN: &str = "/api/auth/login";
const RESTORE: &str = "/api/auth/session/restore";
const LOGOUT: &str = "/api/auth/logout";

fn fixture(profile: CookieProfile) -> (Router, &'static str) {
    let origin = match profile {
        CookieProfile::LoopbackHttp => "http://127.0.0.1:8000",
        CookieProfile::Https => "https://127.0.0.1:8000",
    };
    (
        super::super::observability::instrument(routes(
            Arc::new(Stub),
            RegistrationHttpConfig::new(origin.into(), None),
            profile,
            "127.0.0.1:8000".into(),
        )),
        origin,
    )
}

fn request(path: &str, origin: &str) -> axum::http::request::Builder {
    HttpRequest::post(path)
        .header("host", "127.0.0.1:8000")
        .header("origin", origin)
        .header("x-stadtconnect-intent", "same-origin")
        .extension(ConnectInfo(
            "127.0.0.1:5000".parse::<std::net::SocketAddr>().unwrap(),
        ))
}

async fn inspect(app: &Router, request: Request, status: u16) -> (HeaderMap, serde_json::Value) {
    let response = app.clone().oneshot(request).await.unwrap();
    assert_eq!(response.status(), status);
    let (parts, body) = response.into_parts();
    assert_eq!(parts.headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(parts.headers[header::REFERRER_POLICY], "no-referrer");
    let id = parts.headers["x-request-id"].to_str().unwrap();
    assert_eq!(Uuid::parse_str(id).unwrap().get_version_num(), 4);
    let bytes = to_bytes(body, 8192).await.unwrap();
    if status == 204 {
        assert!(bytes.is_empty());
        return (parts.headers, serde_json::Value::Null);
    }
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert!(!body.to_string().contains("secret-passphrase"));
    if status >= 400 {
        assert_eq!(
            parts.headers[header::CONTENT_TYPE],
            "application/problem+json"
        );
        assert_eq!(body["requestId"], id);
        assert_eq!(body["status"], status);
        assert!(!parts.headers.contains_key(header::SET_COOKIE));
    }
    (parts.headers, body)
}

#[tokio::test]
async fn implements_auth_contract_and_exact_cookie_profiles() {
    let spec: serde_json::Value =
        yaml_serde::from_str(include_str!("../../../../../../doc/current/openapi.yaml")).unwrap();
    let session_schema = &spec["components"]["schemas"]["SessionResponse"];
    for profile in [CookieProfile::LoopbackHttp, CookieProfile::Https] {
        let (app, origin) = fixture(profile);
        let path = &spec["paths"][LOGIN]["post"];
        for status in [
            "200", "400", "401", "403", "409", "413", "415", "429", "500", "503",
        ] {
            assert!(path["responses"].get(status).is_some());
        }
        let (headers, login) = inspect(
            &app,
            request(LOGIN, origin)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    r#"{"email":"valid","password":"secret-passphrase"}"#,
                ))
                .unwrap(),
            200,
        )
        .await;
        assert_eq!(headers[header::CONTENT_TYPE], "application/json");
        let fields = login.as_object().unwrap();
        assert_eq!(
            fields.len(),
            session_schema["required"].as_array().unwrap().len()
        );
        assert!(
            session_schema["required"]
                .as_array()
                .unwrap()
                .iter()
                .all(|field| fields.contains_key(field.as_str().unwrap()))
        );
        assert_eq!(
            login["account"],
            json!({ "id": Uuid::nil().to_string(), "displayName": "Probe" })
        );
        assert_eq!(login["tokenType"], "Bearer");
        let cookie = headers[header::SET_COOKIE].to_str().unwrap();
        assert_eq!(
            cookie,
            match profile {
                CookieProfile::LoopbackHttp =>
                    "stadtconnect_dev_restore=restore; Path=/; HttpOnly; SameSite=Strict; Max-Age=86400",
                CookieProfile::Https =>
                    "__Host-stadtconnect_restore=restore; Path=/; HttpOnly; SameSite=Strict; Max-Age=86400; Secure",
            }
        );
        let (headers, restored) = inspect(
            &app,
            request(RESTORE, origin)
                .header(header::COOKIE, format!("{}=restore", profile.name()))
                .body(Body::empty())
                .unwrap(),
            200,
        )
        .await;
        assert!(!headers.contains_key(header::SET_COOKIE));
        assert_eq!(restored, login);
        let wrong_name = match profile {
            CookieProfile::LoopbackHttp => CookieProfile::Https.name(),
            CookieProfile::Https => CookieProfile::LoopbackHttp.name(),
        };
        for cookie in [
            format!("{wrong_name}=restore"),
            format!("{}=restore; {}=restore", profile.name(), profile.name()),
            format!("{}=bad", profile.name()),
        ] {
            let (headers, rejected) = inspect(
                &app,
                request(RESTORE, origin)
                    .header(header::COOKIE, cookie)
                    .body(Body::empty())
                    .unwrap(),
                401,
            )
            .await;
            assert_eq!(rejected["code"], "SESSION_NOT_RESTORABLE");
            assert_eq!(
                headers[header::WWW_AUTHENTICATE],
                r#"StadtConnect-Session realm="stadtconnect""#
            );
        }
        let (headers, _) = inspect(
            &app,
            request(LOGOUT, origin)
                .header(header::AUTHORIZATION, "bEaReR bearer")
                .body(Body::empty())
                .unwrap(),
            204,
        )
        .await;
        assert!(!headers.contains_key(header::SET_COOKIE));
        assert!(
            spec["paths"][RESTORE]["post"]["responses"]["200"]["headers"]
                .get("Set-Cookie")
                .is_none()
        );
        assert!(spec["paths"][LOGOUT]["post"]["responses"]["204"]["content"].is_null());
    }
}

#[tokio::test]
async fn rejects_bad_headers_methods_and_payloads_with_stable_problems() {
    let (app, origin) = fixture(CookieProfile::LoopbackHttp);
    for (req, status, code) in [
        (
            request(LOGIN, origin)
                .header("origin", origin)
                .body(Body::empty()),
            403,
            "CSRF_REJECTED",
        ),
        (
            request(LOGIN, origin)
                .header("sec-fetch-site", "cross-site")
                .body(Body::empty()),
            403,
            "CSRF_REJECTED",
        ),
        (
            request(LOGIN, origin)
                .header("host", "not-local.invalid")
                .body(Body::empty()),
            403,
            "CSRF_REJECTED",
        ),
        (
            request(LOGIN, origin).body(Body::empty()),
            415,
            "UNSUPPORTED_MEDIA_TYPE",
        ),
        (
            request(LOGIN, origin)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"email":"a","email":"a"}"#)),
            400,
            "MALFORMED_REQUEST",
        ),
        (
            request(LOGIN, origin)
                .header("content-type", "application/json")
                .body(Body::from(r#"{"email":"a","userId":"x"}"#)),
            400,
            "MALFORMED_REQUEST",
        ),
        (
            request(LOGIN, origin)
                .header("content-type", "application/json")
                .body(Body::from("[]")),
            400,
            "MALFORMED_REQUEST",
        ),
        (
            request(LOGIN, origin)
                .header("content-type", "application/json")
                .body(Body::from(" ".repeat(8193))),
            413,
            "PAYLOAD_TOO_LARGE",
        ),
        (
            request("/api/auth/login?token=bogus", origin).body(Body::empty()),
            400,
            "MALFORMED_REQUEST",
        ),
        (
            request(RESTORE, origin).body(Body::from("x")),
            400,
            "MALFORMED_REQUEST",
        ),
        (
            request(RESTORE, origin).body(Body::from(" ".repeat(8193))),
            413,
            "PAYLOAD_TOO_LARGE",
        ),
        (
            request(LOGOUT, origin)
                .header("authorization", "Bearer bearer")
                .body(Body::from("x")),
            400,
            "MALFORMED_REQUEST",
        ),
        (
            HttpRequest::get(LOGIN).body(Body::empty()),
            405,
            "METHOD_NOT_ALLOWED",
        ),
    ] {
        let (_, payload) = inspect(&app, req.unwrap(), status).await;
        assert_eq!(payload["code"], code);
    }

    for (name, status, code) in [
        ("wrong", 401, "AUTH_INVALID_CREDENTIALS"),
        ("unknown", 401, "AUTH_INVALID_CREDENTIALS"),
        ("rate", 429, "RATE_LIMITED"),
        ("limit", 409, "SESSION_LIMIT_REACHED"),
        ("busy", 503, "SERVICE_UNAVAILABLE"),
        ("internal", 500, "INTERNAL_ERROR"),
    ] {
        let body = json!({"email": name, "password": "secret-passphrase"});
        let (headers, actual) = inspect(
            &app,
            request(LOGIN, origin)
                .header("content-type", "application/json")
                .body(Body::from(body.to_string()))
                .unwrap(),
            status,
        )
        .await;
        assert_eq!(actual["code"], code);
        if status == 401 {
            assert_eq!(
                headers[header::WWW_AUTHENTICATE],
                r#"StadtConnect-Credentials realm="stadtconnect""#
            );
        }
        if status == 429 {
            assert_eq!(headers[header::RETRY_AFTER], "900");
        }
    }

    let (headers, body) = inspect(
        &app,
        request(RESTORE, origin)
            .header(header::COOKIE, "stadtconnect_dev_restore=limit")
            .body(Body::empty())
            .unwrap(),
        429,
    )
    .await;
    assert_eq!(headers[header::RETRY_AFTER], "1");
    assert_eq!(body["code"], "ACCESS_TOKEN_LIMIT_REACHED");
}

#[tokio::test]
async fn requires_single_bearer_header_and_ignores_client_identity() {
    let (app, origin) = fixture(CookieProfile::LoopbackHttp);
    let (headers, body) = inspect(
        &app,
        request(LOGOUT, origin)
            .header("cookie", "stadtconnect_dev_restore=bearer")
            .header("x-user-id", Uuid::new_v4().to_string())
            .body(Body::empty())
            .unwrap(),
        401,
    )
    .await;
    assert_eq!(
        headers[header::WWW_AUTHENTICATE],
        r#"Bearer realm="stadtconnect""#
    );
    assert_eq!(body["code"], "AUTH_REQUIRED");
    for values in [
        vec!["Bearer"],
        vec!["Basic bearer"],
        vec!["Bearer x"],
        vec!["Bearer bearer", "Bearer bearer"],
    ] {
        let mut req = request(LOGOUT, origin);
        for value in values {
            req = req.header(header::AUTHORIZATION, value);
        }
        let (headers, body) = inspect(&app, req.body(Body::empty()).unwrap(), 401).await;
        assert_eq!(
            headers[header::WWW_AUTHENTICATE],
            r#"Bearer realm="stadtconnect", error="invalid_token""#
        );
        assert_eq!(body["code"], "AUTH_INVALID_TOKEN");
    }
}
