use std::time::Duration;

use axum::http::{HeaderMap, header};
use stadtconnect_core::{
    application::participations::Participations,
    domain::sessions::BearerDigest,
    ports::sessions::{SessionRepository, SessionTokens},
};
use zeroize::Zeroizing;

use crate::crypto::OpaqueTokens;

use super::{
    creation::{auth, backend_pid, blocked_backend, session},
    *,
};

const HOST: u128 = 10;
const FIRST_MEMBER: u128 = 11;
const SECOND_MEMBER: u128 = 12;
const MEETUP_LOCK: &str = "SELECT id FROM meetups WHERE id = $1 FOR UPDATE";
const SESSION_LOCK: &str = "SELECT expires_at FROM sessions";

fn routes(pool: &PgPool, limiter: &PostgresRateLimiter) -> Router {
    let sessions = PostgresSessions::new(pool.clone(), limiter.clone());
    let adapter = PostgresParticipations::new(pool.clone(), sessions.clone());
    let app = http::with_participations(
        Router::new(),
        Participations::new(adapter),
        auth(pool, limiter, sessions),
        limiter.clone(),
    );
    http::with_public_meetups(
        app,
        PublicMeetups::new(PostgresMeetups::new(pool.clone()), FixedClock),
        limiter.clone(),
        RegistrationHttpConfig::new("http://127.0.0.1:8000".into(), None),
    )
}

async fn call(
    app: &Router,
    method: Method,
    path: &str,
    token: Option<&str>,
    body: impl Into<Body>,
    expected: u16,
) -> (HeaderMap, Value) {
    let mut request = Request::builder().method(method.clone()).uri(path);
    if let Some(token) = token {
        request = request.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let response = app
        .clone()
        .oneshot(request.body(body.into()).unwrap())
        .await
        .unwrap();
    let (parts, body) = response.into_parts();
    assert_eq!(parts.status, expected, "{method} {path}");
    let headers = parts.headers;
    assert_eq!(headers[header::CACHE_CONTROL], "no-store");
    assert_eq!(headers[header::REFERRER_POLICY], "no-referrer");
    let id = Uuid::parse_str(headers["x-request-id"].to_str().unwrap()).unwrap();
    assert_eq!(id.get_version_num(), 4);
    let bytes = to_bytes(body, 16_384).await.unwrap();
    if expected != 204 {
        assert_eq!(
            headers[header::CONTENT_TYPE],
            if expected < 400 {
                "application/json"
            } else {
                "application/problem+json"
            }
        );
    }
    if method == Method::HEAD || expected == 204 {
        assert!(bytes.is_empty());
        return (headers, Value::Null);
    }
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    if expected >= 400 {
        assert_eq!(body["requestId"], id.to_string());
        assert_eq!(body["status"], expected);
        let slug = body["code"]
            .as_str()
            .unwrap()
            .to_ascii_lowercase()
            .replace('_', "-");
        assert_eq!(body["type"], format!("urn:stadtconnect:problem:{slug}"));
        assert!(!headers.contains_key(header::LOCATION));
    }
    (headers, body)
}

async fn create_fixture(admin: &PgPool, number: u128, capacity: i16, member: bool) -> Uuid {
    let start: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp() + interval '1 day'")
        .fetch_one(admin)
        .await
        .unwrap();
    let mut tx = admin.begin().await.unwrap();
    insert_meetup(&mut tx, number, &start.to_rfc3339(), capacity, false)
        .await
        .unwrap();
    participation(&mut tx, number, HOST).await.unwrap();
    if member {
        participation(&mut tx, number, FIRST_MEMBER).await.unwrap();
    }
    tx.commit().await.unwrap();
    Uuid::from_u128(number)
}

async fn members(admin: &PgPool, id: Uuid) -> Vec<Uuid> {
    sqlx::query_scalar("SELECT user_id FROM participations WHERE meetup_id = $1 ORDER BY user_id")
        .bind(id)
        .fetch_all(admin)
        .await
        .unwrap()
}

fn call_in_background(
    app: &Router,
    method: Method,
    path: &str,
    token: &str,
    expected: u16,
) -> tokio::task::JoinHandle<(HeaderMap, Value)> {
    let app = app.clone();
    let path = path.to_owned();
    let token = Zeroizing::new(token.to_owned());
    tokio::spawn(
        async move { call(&app, method, &path, Some(&token), Body::empty(), expected).await },
    )
}

async fn lock_meetup(admin: &PgPool, id: Uuid) -> Transaction<'static, Postgres> {
    let mut tx = admin.begin().await.unwrap();
    sqlx::query(MEETUP_LOCK)
        .bind(id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx
}

fn assert_openapi() {
    let spec: Value = yaml_serde::from_str(include_str!(
        "../../../../../../../doc/current/openapi.yaml"
    ))
    .unwrap();
    let paths = &spec["paths"];
    let participants = &paths["/api/meetups/{id}/participants"];
    let own = &paths["/api/meetups/{id}/participants/me"];
    for (op, statuses) in [
        (
            &participants["post"],
            &[
                "201", "400", "401", "404", "409", "413", "429", "500", "503",
            ][..],
        ),
        (
            &own["delete"],
            &[
                "204", "400", "401", "403", "404", "409", "413", "429", "500", "503",
            ],
        ),
        (&own["get"], &["200", "400", "401", "404", "500", "503"]),
        (&own["head"], &["200", "400", "401", "404", "500", "503"]),
    ] {
        assert_eq!(op["security"], json!([{"BearerAuth": []}]));
        assert!(op.get("requestBody").is_none());
        assert_eq!(
            op["responses"]
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            statuses
        );
    }
    let created = &participants["post"]["responses"]["201"];
    assert_eq!(created["headers"]["Location"]["required"], true);
    for response in [created, &own["get"]["responses"]["200"]] {
        assert_eq!(
            response["content"]["application/json"]["schema"]["$ref"],
            "#/components/schemas/OwnParticipation"
        );
    }
    for response in [
        &own["head"]["responses"]["200"],
        &own["delete"]["responses"]["204"],
    ] {
        assert!(response.get("content").is_none());
    }
}

pub(super) async fn assert_participation_contract(
    admin: &PgPool,
    pool: &PgPool,
    second_pool: &PgPool,
    limiter: &PostgresRateLimiter,
) {
    assert_openapi();
    sqlx::query("INSERT INTO users VALUES ($1, 'Synthetische Konkurrenz', 's16@stud.th-mannheim.de', '2000-01-01', 'synthetic-hash', now())")
        .bind(Uuid::from_u128(SECOND_MEMBER)).execute(admin).await.unwrap();
    let app = routes(pool, limiter);
    let other = routes(
        second_pool,
        &PostgresRateLimiter::new(second_pool.clone(), [4; 32], TEST_REGISTRATION_LIMITS),
    );
    let (_, host) = session(admin, HOST, false, false).await;
    let (_, first) = session(admin, FIRST_MEMBER, false, false).await;
    let (_, second) = session(admin, SECOND_MEMBER, false, false).await;
    let id = create_fixture(admin, 60, 2, false).await;
    let detail = format!("/api/meetups/{id}");
    let join = format!("{detail}/participants");
    let own = format!("{join}/me");

    assert_eq!(
        call(&app, Method::GET, &own, Some(&host), "", 200).await.1["status"],
        "host"
    );
    assert_eq!(
        call(&app, Method::GET, &own, Some(&first), "", 200).await.1,
        json!({"meetupId":id.to_string(), "status":"none", "joinedAt":null})
    );
    let (headers, _) = call(&app, Method::HEAD, &own, None, "", 401).await;
    assert_eq!(
        headers[header::WWW_AUTHENTICATE],
        r#"Bearer realm="stadtconnect""#
    );
    assert_eq!(
        call(&app, Method::DELETE, &own, Some(&host), "", 403)
            .await
            .1["code"],
        "HOST_WITHDRAWAL_FORBIDDEN"
    );
    assert_eq!(
        call(&app, Method::POST, &join, Some(&first), "{}", 400)
            .await
            .1["code"],
        "MALFORMED_REQUEST"
    );
    assert_eq!(
        call(
            &app,
            Method::DELETE,
            &own,
            Some(&first),
            " ".repeat(8193),
            413
        )
        .await
        .1["code"],
        "PAYLOAD_TOO_LARGE"
    );
    assert_eq!(
        call(
            &app,
            Method::GET,
            &format!("{own}?userId=12"),
            Some(&first),
            "",
            400
        )
        .await
        .1["code"],
        "MALFORMED_REQUEST"
    );
    let (headers, problem) = call(&app, Method::PUT, &own, Some(&first), "", 405).await;
    assert_eq!(problem["code"], "METHOD_NOT_ALLOWED");
    let mut allow: Vec<_> = headers[header::ALLOW]
        .to_str()
        .unwrap()
        .split(',')
        .map(str::trim)
        .collect();
    allow.sort_unstable();
    assert_eq!(allow, ["DELETE", "GET", "HEAD"]);
    let foreign_participant = format!("{join}/{}", Uuid::from_u128(FIRST_MEMBER));
    assert_eq!(
        call(
            &app,
            Method::DELETE,
            &foreign_participant,
            Some(&second),
            "",
            404
        )
        .await
        .1["code"],
        "NOT_FOUND"
    );
    let unknown = format!("/api/meetups/{}/participants", Uuid::nil());
    assert_eq!(
        call(&app, Method::POST, &unknown, Some(&first), "", 404)
            .await
            .1["code"],
        "MEETUP_NOT_FOUND"
    );
    call(
        &app,
        Method::HEAD,
        &format!("{unknown}/me"),
        Some(&first),
        "",
        404,
    )
    .await;
    call(
        &app,
        Method::POST,
        "/api/meetups/kein-uuid-wert/participants",
        Some(&first),
        "",
        400,
    )
    .await;
    for (expired_session, expired_bearer) in [(true, false), (false, true)] {
        let (_, expired) = session(admin, FIRST_MEMBER, expired_session, expired_bearer).await;
        let (headers, problem) = call(&app, Method::POST, &join, Some(&expired), "", 401).await;
        assert_eq!(
            headers[header::WWW_AUTHENTICATE],
            r#"Bearer realm="stadtconnect", error="invalid_token""#
        );
        assert_eq!(problem["code"], "AUTH_INVALID_TOKEN");
    }

    let mut gate = lock_meetup(admin, id).await;
    let blocker = backend_pid(&mut gate).await;
    let left = call_in_background(&app, Method::POST, &join, &first, 201);
    let first_pid = blocked_backend(admin, blocker, MEETUP_LOCK).await;
    let right = call_in_background(&other, Method::POST, &join, &second, 409);
    let second_pid = blocked_backend(admin, first_pid, MEETUP_LOCK).await;
    assert_ne!(first_pid, second_pid);
    gate.commit().await.unwrap();
    let (created_headers, created) = left.await.unwrap();
    assert_eq!(created_headers[header::LOCATION], own);
    assert_eq!(created["status"], "confirmed");
    assert!(
        created["joinedAt"]
            .as_str()
            .unwrap()
            .parse::<DateTime<Utc>>()
            .is_ok()
    );
    assert_eq!(right.await.unwrap().1["code"], "MEETUP_FULL");
    assert_eq!(
        call(&other, Method::GET, &own, Some(&first), "", 200)
            .await
            .1,
        created
    );
    call(&other, Method::HEAD, &own, Some(&first), "", 200).await;
    assert_eq!(
        call(&app, Method::POST, &join, Some(&first), "", 409)
            .await
            .1["code"],
        "ALREADY_JOINED"
    );
    call(&app, Method::DELETE, &own, Some(&second), "", 204).await;
    assert_eq!(
        members(admin, id).await,
        [Uuid::from_u128(HOST), Uuid::from_u128(FIRST_MEMBER)]
    );
    let public = request(&app, Method::GET, &detail, StatusCode::OK).await;
    assert_eq!(public["availablePlaces"], 0);
    assert_eq!(public["host"], json!({"displayName":"Synthetischer Host"}));
    assert!(public.get("participants").is_none());
    assert!(public.get("joinedAt").is_none());

    let mut gate = lock_meetup(admin, id).await;
    let blocker = backend_pid(&mut gate).await;
    let withdraw = call_in_background(&app, Method::DELETE, &own, &first, 204);
    let withdraw_pid = blocked_backend(admin, blocker, MEETUP_LOCK).await;
    let next = call_in_background(&other, Method::POST, &join, &second, 201);
    blocked_backend(admin, withdraw_pid, MEETUP_LOCK).await;
    gate.commit().await.unwrap();
    withdraw.await.unwrap();
    next.await.unwrap();
    assert_eq!(
        members(admin, id).await,
        [Uuid::from_u128(HOST), Uuid::from_u128(SECOND_MEMBER)]
    );
    call(&app, Method::DELETE, &own, Some(&first), "", 204).await;
    assert_eq!(
        call(&app, Method::GET, &own, Some(&first), "", 200).await.1["status"],
        "none"
    );
    call(&other, Method::DELETE, &own, Some(&second), "", 204).await;
    assert_eq!(
        request(&app, Method::GET, &detail, StatusCode::OK).await["availablePlaces"],
        1
    );

    let free_id = create_fixture(admin, 66, 3, true).await;
    let free_detail = format!("/api/meetups/{free_id}");
    assert_eq!(
        request(&app, Method::GET, &free_detail, StatusCode::OK).await["availablePlaces"],
        1,
    );
    assert_eq!(
        call(
            &app,
            Method::POST,
            &format!("{free_detail}/participants"),
            Some(&first),
            "",
            409
        )
        .await
        .1["code"],
        "ALREADY_JOINED"
    );

    assert_start_after_wait(&app, admin, &first, &second).await;
    assert_expiry_after_wait(&app, admin).await;
    assert_logout_order(&app, admin, pool, limiter).await;
    assert_rollback(&app, admin, &first).await;

    sqlx::query(
        "INSERT INTO rate_limit_buckets (scope, key_digest, window_started_at, expires_at, used)
         SELECT bucket.scope, bucket.key_digest, window_start, window_start + interval '1 minute', 60
         FROM (SELECT DISTINCT scope, key_digest FROM rate_limit_buckets WHERE scope = 'meetup-write-account') bucket
         CROSS JOIN date_bin(interval '1 minute', statement_timestamp(), TIMESTAMPTZ '2000-01-01') window_now
         CROSS JOIN generate_series(window_now, window_now + interval '1 minute', interval '1 minute') window_start
         ON CONFLICT (scope, key_digest, window_started_at) DO UPDATE SET used = EXCLUDED.used",
    ).execute(admin).await.unwrap();
    for (app, method, path) in [(&app, Method::POST, &join), (&other, Method::DELETE, &own)] {
        let (headers, problem) = call(app, method, path, Some(&first), "", 429).await;
        assert_eq!(problem["code"], "RATE_LIMITED");
        let delay: u64 = headers[header::RETRY_AFTER]
            .to_str()
            .unwrap()
            .parse()
            .unwrap();
        assert!((1..=60).contains(&delay));
    }
    call(&app, Method::GET, &own, Some(&first), "", 200).await;
}

async fn after_deadline(tx: &mut Transaction<'_, Postgres>, deadline: DateTime<Utc>) {
    let before: bool = sqlx::query_scalar("SELECT clock_timestamp() < $1::timestamptz")
        .bind(deadline)
        .fetch_one(&mut **tx)
        .await
        .unwrap();
    assert!(before, "Die Anfrage muss vor Ablauf an der Sperre warten");
    sqlx::query("SELECT pg_sleep(GREATEST(0, EXTRACT(EPOCH FROM $1::timestamptz - clock_timestamp())) + 0.01)")
        .bind(deadline).execute(&mut **tx).await.unwrap();
}

async fn assert_start_after_wait(app: &Router, admin: &PgPool, first: &str, second: &str) {
    for (number, method, suffix, token) in [
        (61, Method::POST, "", second),
        (62, Method::DELETE, "/me", first),
    ] {
        let id = create_fixture(admin, number, 3, true).await;
        let before = members(admin, id).await;
        let mut gate = lock_meetup(admin, id).await;
        let blocker = backend_pid(&mut gate).await;
        let starts_at: DateTime<Utc> = sqlx::query_scalar("UPDATE meetups SET starts_at = clock_timestamp() + interval '500 milliseconds' WHERE id = $1 RETURNING starts_at")
            .bind(id).fetch_one(&mut *gate).await.unwrap();
        let write = call_in_background(
            app,
            method,
            &format!("/api/meetups/{id}/participants{suffix}"),
            token,
            409,
        );
        blocked_backend(admin, blocker, MEETUP_LOCK).await;
        after_deadline(&mut gate, starts_at).await;
        gate.commit().await.unwrap();
        assert_eq!(write.await.unwrap().1["code"], "MEETUP_STARTED");
        assert_eq!(members(admin, id).await, before);
    }
}

async fn assert_expiry_after_wait(app: &Router, admin: &PgPool) {
    let id = create_fixture(admin, 63, 2, false).await;
    let (session_id, token) = session(admin, FIRST_MEMBER, false, false).await;
    let mut gate = lock_meetup(admin, id).await;
    let blocker = backend_pid(&mut gate).await;
    let expiry: DateTime<Utc> = sqlx::query_scalar("UPDATE session_access_tokens SET expires_at = clock_timestamp() + interval '500 milliseconds' WHERE session_id = $1 RETURNING expires_at")
        .bind(session_id).fetch_one(admin).await.unwrap();
    let write = call_in_background(
        app,
        Method::POST,
        &format!("/api/meetups/{id}/participants"),
        &token,
        401,
    );
    blocked_backend(admin, blocker, MEETUP_LOCK).await;
    after_deadline(&mut gate, expiry).await;
    gate.commit().await.unwrap();
    assert_eq!(write.await.unwrap().1["code"], "AUTH_INVALID_TOKEN");
    assert_eq!(members(admin, id).await, [Uuid::from_u128(HOST)]);
}

async fn assert_logout_order(
    app: &Router,
    admin: &PgPool,
    pool: &PgPool,
    limiter: &PostgresRateLimiter,
) {
    let sessions = PostgresSessions::new(pool.clone(), limiter.clone());
    let id = create_fixture(admin, 64, 2, false).await;
    let join = format!("/api/meetups/{id}/participants");
    for logout_first in [true, false] {
        let (session_id, token) = session(admin, FIRST_MEMBER, false, false).await;
        let actor = sessions
            .authenticate(BearerDigest(OpaqueTokens.digest(&token).unwrap()))
            .await
            .unwrap();
        let logout = || {
            let sessions = sessions.clone();
            tokio::spawn(async move { sessions.logout(actor).await.unwrap() })
        };

        if logout_first {
            let mut gate = admin.begin().await.unwrap();
            let blocker = backend_pid(&mut gate).await;
            sqlx::query("SELECT id FROM sessions WHERE id = $1 FOR UPDATE")
                .bind(session_id)
                .execute(&mut *gate)
                .await
                .unwrap();
            let revoke = logout();
            let revoke_pid = blocked_backend(admin, blocker, SESSION_LOCK).await;
            let write = call_in_background(app, Method::POST, &join, &token, 401);
            blocked_backend(admin, revoke_pid, SESSION_LOCK).await;
            // Die wartende Mutation darf die Treffenszeile noch nicht gesperrt haben.
            sqlx::query("SELECT id FROM meetups WHERE id = $1 FOR UPDATE NOWAIT")
                .bind(id)
                .execute(&mut *gate)
                .await
                .unwrap();
            gate.commit().await.unwrap();
            revoke.await.unwrap();
            assert_eq!(write.await.unwrap().1["code"], "AUTH_INVALID_TOKEN");
            assert_eq!(members(admin, id).await, [Uuid::from_u128(HOST)]);
        } else {
            let mut gate = lock_meetup(admin, id).await;
            let blocker = backend_pid(&mut gate).await;
            let write = call_in_background(app, Method::POST, &join, &token, 201);
            let writer_pid = blocked_backend(admin, blocker, MEETUP_LOCK).await;
            let revoke = logout();
            blocked_backend(admin, writer_pid, SESSION_LOCK).await;
            gate.commit().await.unwrap();
            write.await.unwrap();
            revoke.await.unwrap();
            assert_eq!(
                members(admin, id).await,
                [Uuid::from_u128(HOST), Uuid::from_u128(FIRST_MEMBER)]
            );
        }
        let own = format!("{join}/me");
        assert_eq!(
            call(app, Method::DELETE, &own, Some(&token), "", 401)
                .await
                .1["code"],
            "AUTH_INVALID_TOKEN"
        );
        call(app, Method::GET, &own, Some(&token), "", 401).await;
    }
}

async fn assert_rollback(app: &Router, admin: &PgPool, token: &str) {
    let id = create_fixture(admin, 65, 2, false).await;
    let join = format!("/api/meetups/{id}/participants");
    let own = format!("{join}/me");
    let mut gate = lock_meetup(admin, id).await;
    let blocker = backend_pid(&mut gate).await;
    let write = call_in_background(app, Method::POST, &join, token, 503);
    blocked_backend(admin, blocker, MEETUP_LOCK).await;
    assert_eq!(write.await.unwrap().1["code"], "SERVICE_UNAVAILABLE");
    gate.rollback().await.unwrap();
    assert_eq!(members(admin, id).await, [Uuid::from_u128(HOST)]);

    sqlx::raw_sql(
        "CREATE FUNCTION fail_participation_commit() RETURNS trigger LANGUAGE plpgsql AS
            $$ BEGIN RAISE EXCEPTION 'synthetischer Commitfehler'; END; $$;
         CREATE CONSTRAINT TRIGGER fail_participation_commit
            AFTER INSERT OR DELETE ON participations DEFERRABLE INITIALLY DEFERRED
            FOR EACH ROW EXECUTE FUNCTION fail_participation_commit();",
    )
    .execute(admin)
    .await
    .unwrap();
    let (_, problem) = call(app, Method::POST, &join, Some(token), "", 500).await;
    assert_eq!(problem["code"], "INTERNAL_ERROR");
    assert!(problem.get("detail").is_none());
    assert_eq!(members(admin, id).await, [Uuid::from_u128(HOST)]);
    let enrolled = Uuid::from_u128(64);
    let mut before = members(admin, enrolled).await;
    assert_eq!(before.pop(), Some(Uuid::from_u128(FIRST_MEMBER)));
    let enrolled_own = format!("/api/meetups/{enrolled}/participants/me");
    assert_eq!(
        call(app, Method::DELETE, &enrolled_own, Some(token), "", 500)
            .await
            .1["code"],
        "INTERNAL_ERROR"
    );
    before.push(Uuid::from_u128(FIRST_MEMBER));
    assert_eq!(members(admin, enrolled).await, before);
    sqlx::raw_sql("DROP TRIGGER fail_participation_commit ON participations; DROP FUNCTION fail_participation_commit();")
        .execute(admin).await.unwrap();

    tokio::time::timeout(
        Duration::from_secs(2),
        call(app, Method::POST, &join, Some(token), "", 201),
    )
    .await
    .unwrap();
    call(app, Method::DELETE, &own, Some(token), "", 204).await;
}
