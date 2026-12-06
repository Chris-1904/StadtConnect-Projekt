use std::{sync::Arc, time::Duration};

use axum::http::{HeaderMap, header};
use stadtconnect_core::{
    application::{meetups::CreateMeetups, sessions::AccountSessions},
    domain::accounts::UniversityDomains,
    ports::sessions::SessionTokens,
};
use zeroize::Zeroizing;

use crate::{
    crypto::{Argon2id, OpaqueTokens},
    postgres::PostgresAccounts,
};

use super::*;

const HOST: u128 = 10;
const COLLECTION: &str = "/api/meetups";

pub(super) fn auth(
    pool: &PgPool,
    limiter: &PostgresRateLimiter,
    sessions: PostgresSessions,
) -> Arc<impl stadtconnect_core::ports::sessions::AuthenticateBearer + 'static> {
    Arc::new(AccountSessions::new(
        PostgresAccounts::new(pool.clone()),
        sessions,
        Argon2id::new(),
        OpaqueTokens,
        limiter.clone(),
        UniversityDomains::parse("stud.th-mannheim.de").unwrap(),
    ))
}

pub(super) fn routes(pool: &PgPool, limiter: &PostgresRateLimiter) -> Router {
    let sessions = PostgresSessions::new(pool.clone(), limiter.clone());
    let auth = auth(pool, limiter, sessions.clone());
    let create = CreateMeetups::new(PostgresMeetupWriter::new(pool.clone(), sessions));
    http::with_meetup_creation(Router::new(), create, auth, limiter.clone())
}

pub(super) async fn session(
    admin: &PgPool,
    user: u128,
    expired_session: bool,
    expired_bearer: bool,
) -> (Uuid, Zeroizing<String>) {
    let id = Uuid::new_v4();
    let (token, digest) = OpaqueTokens.generate().unwrap();
    let (_, restore) = OpaqueTokens.generate().unwrap();
    let now: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
        .fetch_one(admin)
        .await
        .unwrap();
    let issued = if expired_session {
        now - chrono::Days::new(2)
    } else {
        now - chrono::TimeDelta::minutes(20)
    };
    let token_issued = if expired_bearer || expired_session {
        issued
    } else {
        now
    };
    let mut tx = admin.begin().await.unwrap();
    sqlx::query("INSERT INTO sessions VALUES ($1, $2, $3, $4, $5)")
        .bind(id)
        .bind(Uuid::from_u128(user))
        .bind(restore.as_slice())
        .bind(issued)
        .bind(issued + chrono::TimeDelta::hours(24))
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlx::query("INSERT INTO session_access_tokens VALUES ($1, $2, $3, $4)")
        .bind(digest.as_slice())
        .bind(id)
        .bind(token_issued)
        .bind(token_issued + chrono::TimeDelta::minutes(10))
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
    (id, token)
}

async fn post(
    app: &Router,
    path: &str,
    bearer: Option<&str>,
    content_type: &str,
    body: String,
    status: StatusCode,
) -> (HeaderMap, Value) {
    let mut req = Request::post(path).header(header::CONTENT_TYPE, content_type);
    if let Some(bearer) = bearer {
        req = req.header(header::AUTHORIZATION, format!("Bearer {bearer}"));
    }
    let response = app
        .clone()
        .oneshot(req.body(Body::from(body)).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), status, "POST {path}");
    let (parts, body) = response.into_parts();
    assert_eq!(parts.headers[header::CACHE_CONTROL], "no-store");
    let id = Uuid::parse_str(parts.headers["x-request-id"].to_str().unwrap()).unwrap();
    assert_eq!(id.get_version_num(), 4);
    let response: Value = serde_json::from_slice(&to_bytes(body, 16384).await.unwrap()).unwrap();
    if status.is_success() {
        assert_eq!(parts.headers[header::CONTENT_TYPE], "application/json");
    } else {
        assert_eq!(
            parts.headers[header::CONTENT_TYPE],
            "application/problem+json"
        );
        assert_eq!(response["requestId"], id.to_string());
        assert_eq!(response["status"], status.as_u16());
        assert!(!parts.headers.contains_key(header::LOCATION));
    }
    (parts.headers, response)
}

async fn counts(admin: &PgPool) -> (i64, i64) {
    sqlx::query_as("SELECT (SELECT count(*) FROM meetups), (SELECT count(*) FROM participations)")
        .fetch_one(admin)
        .await
        .unwrap()
}

pub(super) async fn assert_creation_contract(app: &Router, admin: &PgPool, pool: &PgPool) {
    let spec: Value = yaml_serde::from_str(include_str!(
        "../../../../../../../doc/current/openapi.yaml"
    ))
    .unwrap();
    let operation = &spec["paths"][COLLECTION]["post"];
    assert_eq!(operation["security"], json!([{"BearerAuth": []}]));
    assert_eq!(
        operation["requestBody"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/MeetupCreation"
    );
    assert_eq!(
        operation["responses"]["201"]["content"]["application/json"]["schema"]["$ref"],
        "#/components/schemas/MeetupDetail"
    );
    assert_eq!(
        operation["responses"]
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        ["201", "400", "401", "413", "415", "429", "500", "503"]
    );
    assert_eq!(
        operation["responses"]["201"]["headers"]["Location"]["required"],
        true
    );

    let (session_id, token) = session(admin, HOST, false, false).await;
    let bearer = Some(token.as_str());
    let place: String = sqlx::query_scalar(
        "SELECT id FROM places WHERE 'Basketballplätze' = ANY(categories) ORDER BY id LIMIT 1",
    )
    .fetch_one(admin)
    .await
    .unwrap();
    let sport = json!({
        "kind": "sport", "category": "Basketballplätze", "title": " 🏀 Training ",
        "placeId": place, "startsAt": "2099-10-25T00:30:00Z", "meetingPoint": " Eingang ",
        "maxParticipants": 2, "endsAt": "2099-10-25T01:30:00.123456Z", "description": " Öffentlicher Text "
    });
    let study = json!({
        "kind": "study", "category": "Bibliotheken", "title": "Analysis",
        "placeId": "ma_library_neckarau", "startsAt": "2099-10-25T01:30:00Z", "meetingPoint": "Eingang",
        "maxParticipants": 50, "topic": " Analysis ", "endsAt": null
    });

    assert_eq!(counts(admin).await, (6, 7));
    for (input, available, level, topic) in [
        (&sport, 1, json!("all"), Value::Null),
        (&study, 49, Value::Null, json!("Analysis")),
    ] {
        let (headers, body) = post(
            app,
            COLLECTION,
            bearer,
            "application/json",
            input.to_string(),
            StatusCode::CREATED,
        )
        .await;
        let id = body["id"].as_str().unwrap().parse::<Uuid>().unwrap();
        let location = format!("{COLLECTION}/{id}");
        assert_eq!(headers[header::LOCATION], location);
        assert_eq!(body["availablePlaces"], available);
        assert_eq!(body["level"], level);
        assert_eq!(body["topic"], topic);
        assert_eq!(body["place"]["id"], input["placeId"]);
        assert_eq!(body["host"], json!({"displayName": "Synthetischer Host"}));
        assert_eq!(
            body,
            request(app, Method::GET, &location, StatusCode::OK).await
        );
        assert!(
            request(app, Method::GET, COLLECTION, StatusCode::OK).await["items"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["id"] == body["id"])
        );
        let persisted = sqlx::query_as::<_, (Uuid, Uuid, bool)>(
            "SELECT m.host_id, p.user_id, m.created_at = p.joined_at FROM meetups m
             JOIN participations p ON p.meetup_id = m.id WHERE m.id = $1",
        )
        .bind(id)
        .fetch_all(admin)
        .await
        .unwrap();
        let expected_host = Uuid::from_u128(HOST);
        assert_eq!(persisted, vec![(expected_host, expected_host, true)]);
        let mut keys = spec["components"]["schemas"]["MeetupSummaryFields"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .collect::<Vec<_>>();
        keys.extend(
            spec["components"]["schemas"]["MeetupDetail"]["properties"]
                .as_object()
                .unwrap()
                .keys(),
        );
        keys.sort();
        assert_eq!(body.as_object().unwrap().keys().collect::<Vec<_>>(), keys);
    }
    let committed = counts(admin).await;
    assert_eq!(committed, (8, 9));

    for (field, value, code) in [
        ("placeId", json!("kein-katalogort"), "PLACE_NOT_FOUND"),
        ("placeId", json!("ma_library_neckarau"), "CATEGORY_MISMATCH"),
        ("category", json!("Bibliotheken"), "CATEGORY_MISMATCH"),
        ("category", json!("Unbekannt"), "INVALID_FORMAT"),
        ("kind", json!("other"), "INVALID_FORMAT"),
        ("title", json!(" "), "REQUIRED"),
        ("title", json!(false), "INVALID_FORMAT"),
        ("maxParticipants", json!(1), "OUT_OF_RANGE"),
        ("maxParticipants", json!(51), "OUT_OF_RANGE"),
        ("maxParticipants", json!("2"), "INVALID_FORMAT"),
        (
            "startsAt",
            json!("2000-01-01T00:00:00Z"),
            "START_NOT_IN_FUTURE",
        ),
        ("startsAt", json!("2099-10-25T02:30:00"), "INVALID_FORMAT"),
        (
            "startsAt",
            json!("2099-10-25T02:30:00+01:00"),
            "INVALID_FORMAT",
        ),
        ("startsAt", json!("2099-10-25T02:30:60Z"), "INVALID_FORMAT"),
        (
            "endsAt",
            json!("2099-10-25T00:30:00Z"),
            "END_NOT_AFTER_START",
        ),
        ("topic", json!("Unzulässig"), "UNKNOWN_FIELD"),
        ("description", Value::Null, "INVALID_FORMAT"),
    ] {
        let mut input = sport.clone();
        input[field] = value;
        let (_, error) = post(
            app,
            COLLECTION,
            bearer,
            "application/json",
            input.to_string(),
            StatusCode::BAD_REQUEST,
        )
        .await;
        assert_eq!(error["code"], "VALIDATION_FAILED");
        assert_eq!(error["errors"][0]["code"], code, "{field}");
    }
    for body in [
        format!(
            "{{\"hostId\":\"{}\",{}",
            Uuid::from_u128(11),
            &sport.to_string()[1..]
        ),
        format!("{{\"kind\":\"sport\",{}", &sport.to_string()[1..]),
        "[]".into(),
        "{".into(),
    ] {
        let (_, error) = post(
            app,
            COLLECTION,
            bearer,
            "application/json",
            body,
            StatusCode::BAD_REQUEST,
        )
        .await;
        assert_eq!(error["code"], "MALFORMED_REQUEST");
    }
    let mut missing = study.clone();
    missing.as_object_mut().unwrap().remove("topic");
    let (_, error) = post(
        app,
        COLLECTION,
        bearer,
        "application/json",
        missing.to_string(),
        StatusCode::BAD_REQUEST,
    )
    .await;
    assert_eq!(error["errors"][0]["field"], "/topic");
    assert_eq!(error["errors"][0]["code"], "REQUIRED");

    for (path, media, body, status, code) in [
        (
            "/api/meetups?hostId=synthetic",
            "application/json",
            sport.to_string(),
            StatusCode::BAD_REQUEST,
            "MALFORMED_REQUEST",
        ),
        (
            COLLECTION,
            "text/plain",
            sport.to_string(),
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "UNSUPPORTED_MEDIA_TYPE",
        ),
        (
            COLLECTION,
            "application/json",
            " ".repeat(8193),
            StatusCode::PAYLOAD_TOO_LARGE,
            "PAYLOAD_TOO_LARGE",
        ),
    ] {
        assert_eq!(
            post(app, path, bearer, media, body, status).await.1["code"],
            code
        );
    }

    let (_, expired_bearer) = session(admin, HOST, false, true).await;
    let (_, expired_session) = session(admin, HOST, true, true).await;
    let (revoked_id, revoked) = session(admin, HOST, false, false).await;
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(revoked_id)
        .execute(admin)
        .await
        .unwrap();
    let response = post(
        app,
        COLLECTION,
        None,
        "application/json",
        "malformed".into(),
        StatusCode::UNAUTHORIZED,
    )
    .await;
    assert_eq!(
        response.0[header::WWW_AUTHENTICATE],
        r#"Bearer realm="stadtconnect""#
    );
    assert_eq!(response.1["code"], "AUTH_REQUIRED");
    for token in [
        expired_bearer.as_str(),
        expired_session.as_str(),
        revoked.as_str(),
        "malformed",
    ] {
        let (headers, problem) = post(
            app,
            COLLECTION,
            Some(token),
            "application/json",
            sport.to_string(),
            StatusCode::UNAUTHORIZED,
        )
        .await;
        assert_eq!(
            headers[header::WWW_AUTHENTICATE],
            r#"Bearer realm="stadtconnect", error="invalid_token""#
        );
        assert_eq!(problem["code"], "AUTH_INVALID_TOKEN");
    }

    sqlx::query(
        "ALTER TABLE participations ADD CONSTRAINT s15_fail_insert CHECK (false) NOT VALID",
    )
    .execute(admin)
    .await
    .unwrap();
    let (_, error) = post(
        app,
        COLLECTION,
        bearer,
        "application/json",
        sport.to_string(),
        StatusCode::INTERNAL_SERVER_ERROR,
    )
    .await;
    assert_eq!(error["code"], "INTERNAL_ERROR");
    assert!(!error.to_string().contains("s15_fail_insert"));
    assert_eq!(counts(admin).await, committed);
    sqlx::query("ALTER TABLE participations DROP CONSTRAINT s15_fail_insert")
        .execute(admin)
        .await
        .unwrap();

    let mut gate = admin.begin().await.unwrap();
    sqlx::query("SELECT id FROM sessions WHERE id = $1 FOR UPDATE")
        .bind(session_id)
        .execute(&mut *gate)
        .await
        .unwrap();
    let (_, problem) = post(
        app,
        COLLECTION,
        bearer,
        "application/json",
        sport.to_string(),
        StatusCode::SERVICE_UNAVAILABLE,
    )
    .await;
    assert_eq!(problem["code"], "SERVICE_UNAVAILABLE");
    gate.rollback().await.unwrap();

    assert_start_after_lock(app, admin, session_id, &token, &sport).await;
    assert_revocation_wins(app, admin, session_id, &token, &sport).await;
    assert_eq!(counts(admin).await, committed);
    assert_write_before_logout(app, admin, pool, &sport).await;
    assert_eq!(counts(admin).await, (committed.0 + 1, committed.1 + 1));

    let (_, fresh_token) = session(admin, HOST, false, false).await;
    sqlx::query(
        "INSERT INTO rate_limit_buckets (scope, key_digest, window_started_at, expires_at, used)
         SELECT bucket.scope, bucket.key_digest, window_start, window_start + interval '1 minute', 60
         FROM (SELECT scope, key_digest FROM rate_limit_buckets WHERE scope = 'meetup-write-account' LIMIT 1) bucket
         CROSS JOIN date_bin(interval '1 minute', statement_timestamp(), TIMESTAMPTZ '2000-01-01') window_now
         CROSS JOIN generate_series(window_now, window_now + interval '1 minute', interval '1 minute') window_start
         ON CONFLICT (scope, key_digest, window_started_at) DO UPDATE SET used = EXCLUDED.used",
    ).execute(admin).await.unwrap();
    let (headers, problem) = post(
        app,
        COLLECTION,
        Some(&fresh_token),
        "application/json",
        sport.to_string(),
        StatusCode::TOO_MANY_REQUESTS,
    )
    .await;
    assert_eq!(problem["code"], "RATE_LIMITED");
    assert!(
        (1..=60).contains(
            &headers[header::RETRY_AFTER]
                .to_str()
                .unwrap()
                .parse::<u64>()
                .unwrap()
        )
    );

    let response = app
        .clone()
        .oneshot(Request::put(COLLECTION).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::METHOD_NOT_ALLOWED);
    let mut methods = response.headers()[header::ALLOW]
        .to_str()
        .unwrap()
        .split(',')
        .map(str::trim)
        .collect::<Vec<_>>();
    methods.sort_unstable();
    assert_eq!(methods, ["GET", "HEAD", "POST"]);
}

pub(super) async fn blocked_backend(admin: &PgPool, blocker: i32, prefix: &str) -> i32 {
    tokio::time::timeout(Duration::from_millis(850), async {
        loop {
            let blocked = sqlx::query_scalar(
                "SELECT pid FROM pg_stat_activity WHERE query LIKE $1 AND $2 = ANY(pg_blocking_pids(pid))",
            )
            .bind(format!("{prefix}%"))
            .bind(blocker)
            .fetch_optional(admin)
            .await
            .unwrap();
            if let Some(pid) = blocked {
                return pid;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("Schreibpfad muss an der erwarteten Sperre warten")
}

pub(super) async fn backend_pid(tx: &mut Transaction<'_, Postgres>) -> i32 {
    sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut **tx)
        .await
        .unwrap()
}

async fn assert_start_after_lock(
    app: &Router,
    admin: &PgPool,
    session: Uuid,
    token: &str,
    sport: &Value,
) {
    let mut gate = admin.begin().await.unwrap();
    sqlx::query("SELECT id FROM sessions WHERE id = $1 FOR UPDATE")
        .bind(session)
        .execute(&mut *gate)
        .await
        .unwrap();
    let pid = backend_pid(&mut gate).await;
    let start: DateTime<Utc> =
        sqlx::query_scalar("SELECT clock_timestamp() + interval '450 milliseconds'")
            .fetch_one(&mut *gate)
            .await
            .unwrap();
    let mut input = sport.clone();
    input["startsAt"] = json!(start.to_rfc3339_opts(chrono::SecondsFormat::Micros, true));
    let app = app.clone();
    let token = Zeroizing::new(token.to_owned());
    let write = tokio::spawn(async move {
        post(
            &app,
            COLLECTION,
            Some(&token),
            "application/json",
            input.to_string(),
            StatusCode::BAD_REQUEST,
        )
        .await
    });
    blocked_backend(admin, pid, "SELECT expires_at FROM sessions").await;
    let before_start: bool = sqlx::query_scalar("SELECT clock_timestamp() < $1::timestamptz")
        .bind(start)
        .fetch_one(&mut *gate)
        .await
        .unwrap();
    assert!(before_start);
    sqlx::query("SELECT pg_sleep(GREATEST(0, EXTRACT(EPOCH FROM $1::timestamptz - clock_timestamp())) + 0.01)")
        .bind(start).execute(&mut *gate).await.unwrap();
    gate.commit().await.unwrap();
    assert_eq!(
        write.await.unwrap().1["errors"][0]["code"],
        "START_NOT_IN_FUTURE"
    );
}

async fn assert_revocation_wins(
    app: &Router,
    admin: &PgPool,
    session: Uuid,
    token: &str,
    sport: &Value,
) {
    let mut revoke = admin.begin().await.unwrap();
    let pid = backend_pid(&mut revoke).await;
    sqlx::query("DELETE FROM sessions WHERE id = $1")
        .bind(session)
        .execute(&mut *revoke)
        .await
        .unwrap();
    let app = app.clone();
    let token = Zeroizing::new(token.to_owned());
    let input = sport.to_string();
    let write = tokio::spawn(async move {
        post(
            &app,
            COLLECTION,
            Some(&token),
            "application/json",
            input,
            StatusCode::UNAUTHORIZED,
        )
        .await
    });
    blocked_backend(admin, pid, "SELECT expires_at FROM sessions").await;
    revoke.commit().await.unwrap();
    let (headers, problem) = write.await.unwrap();
    assert_eq!(
        headers[header::WWW_AUTHENTICATE],
        r#"Bearer realm="stadtconnect", error="invalid_token""#
    );
    assert_eq!(problem["code"], "AUTH_INVALID_TOKEN");
}

async fn assert_write_before_logout(app: &Router, admin: &PgPool, pool: &PgPool, sport: &Value) {
    use stadtconnect_core::{domain::sessions::BearerDigest, ports::sessions::SessionRepository};

    let (_, token) = session(admin, HOST, false, false).await;
    let sessions = PostgresSessions::new(
        pool.clone(),
        PostgresRateLimiter::new(pool.clone(), [4; 32], TEST_REGISTRATION_LIMITS),
    );
    let actor = sessions
        .authenticate(BearerDigest(OpaqueTokens.digest(&token).unwrap()))
        .await
        .unwrap();
    let mut gate = admin.begin().await.unwrap();
    let pid = backend_pid(&mut gate).await;
    sqlx::query("LOCK TABLE participations IN SHARE MODE")
        .execute(&mut *gate)
        .await
        .unwrap();
    let create_app = app.clone();
    let input = sport.to_string();
    let create_token = token.clone();
    let write = tokio::spawn(async move {
        post(
            &create_app,
            COLLECTION,
            Some(&create_token),
            "application/json",
            input,
            StatusCode::CREATED,
        )
        .await
    });
    let writer_pid = blocked_backend(admin, pid, "INSERT INTO participations").await;
    let logout = tokio::spawn(async move { sessions.logout(actor).await });
    blocked_backend(admin, writer_pid, "SELECT expires_at FROM sessions").await;
    gate.commit().await.unwrap();
    let (headers, created) = write.await.unwrap();
    logout.await.unwrap().unwrap();
    let path = headers[header::LOCATION].to_str().unwrap();
    assert_eq!(
        request(app, Method::GET, path, StatusCode::OK).await,
        created
    );
    let response = post(
        app,
        COLLECTION,
        Some(&token),
        "application/json",
        sport.to_string(),
        StatusCode::UNAUTHORIZED,
    )
    .await;
    assert_eq!(response.1["code"], "AUTH_INVALID_TOKEN");
}
