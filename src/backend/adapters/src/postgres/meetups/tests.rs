use std::{borrow::Cow, env, net::SocketAddr};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Method, Request, StatusCode},
};
use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::{Connection, Postgres, Transaction};
use stadtconnect_core::{
    application::meetups::PublicMeetups,
    ports::{meetups::GuestReadLimiter, time::Clock},
};
use tower::ServiceExt;
use uuid::Uuid;

use super::tests::{admin_pool, role_url};
use super::*;
use crate::http::{self, RegistrationHttpConfig};

#[path = "tests/creation.rs"]
mod creation;

#[path = "tests/participations.rs"]
mod participations;

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        "2026-10-24T22:00:00Z".parse().unwrap()
    }
}

const TEST_REGISTRATION_LIMITS: RegistrationLimits = RegistrationLimits {
    global_per_minute: 30,
    clients_per_hour: 5,
    emails_per_hour: 3,
};

const FIRST: &str = "/api/meetups/00000000-0000-0000-0000-000000000001";
const STUDY: &str = "/api/meetups/00000000-0000-0000-0000-000000000003";
const PAST: &str = "/api/meetups/00000000-0000-0000-0000-000000000005";

async fn request(app: &Router, method: Method, path: &str, status: StatusCode) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(method.clone())
                .uri(path)
                .extension(ConnectInfo("192.0.2.1:1234".parse::<SocketAddr>().unwrap()))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), status, "{method} {path}");
    assert_eq!(response.headers()["cache-control"], "no-store");
    let id = Uuid::parse_str(response.headers()["x-request-id"].to_str().unwrap()).unwrap();
    assert_eq!(id.get_version_num(), 4);
    let kind = if status.is_success() {
        "application/json"
    } else {
        "application/problem+json"
    };
    assert_eq!(response.headers()["content-type"], kind);
    let body = to_bytes(response.into_body(), 64_000).await.unwrap();
    if method == Method::HEAD {
        assert!(body.is_empty());
        return Value::Null;
    }
    let body: Value = serde_json::from_slice(&body).unwrap();
    if !status.is_success() {
        assert_eq!(body["requestId"], id.to_string());
        assert_eq!(body["status"], status.as_u16());
    }
    body
}

async fn insert_meetup(
    transaction: &mut Transaction<'_, Postgres>,
    number: u128,
    starts_at: &str,
    capacity: i16,
    study: bool,
) -> Result<(), sqlx::Error> {
    let (kind, place, category, level, topic) = if study {
        (
            "study",
            "ma_library_neckarau".to_owned(),
            "Bibliotheken",
            None,
            Some("Analysis"),
        )
    } else {
        let place: String = sqlx::query_scalar("SELECT id FROM places WHERE 'Basketballplätze' = ANY(categories) AND district = 'Lindenhof' ORDER BY id LIMIT 1")
            .fetch_one(&mut **transaction).await?;
        ("sport", place, "Basketballplätze", Some("all"), None)
    };
    sqlx::query(
        "INSERT INTO meetups (id, host_id, place_id, kind, category, title, starts_at,
        ends_at, meeting_point, max_participants, level, topic, created_at)
        VALUES ($1, $2, $3, $4, $5, '<Treffen>', $6, $7, 'Eingang', $8, $9, $10, '2026-10-01')",
    )
    .bind(Uuid::from_u128(number))
    .bind(Uuid::from_u128(10))
    .bind(place)
    .bind(kind)
    .bind(category)
    .bind(starts_at.parse::<DateTime<Utc>>().unwrap())
    .bind(study.then(|| "2026-10-26T00:00:00Z".parse::<DateTime<Utc>>().unwrap()))
    .bind(capacity)
    .bind(level)
    .bind(topic)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

async fn participation(
    transaction: &mut Transaction<'_, Postgres>,
    meetup: u128,
    user: u128,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO participations VALUES ($1, $2, '2026-10-01')")
        .bind(Uuid::from_u128(meetup))
        .bind(Uuid::from_u128(user))
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

fn sqlstate(error: sqlx::Error, expected: &str) {
    assert_eq!(
        error
            .as_database_error()
            .and_then(|error| error.code())
            .as_deref(),
        Some(expected)
    );
}

#[tokio::test]
#[ignore = "benötigt isoliertes PostgreSQL und STADTCONNECT_TEST_DATABASE_URL"]
async fn postgres_meetup_upgrade_constraints_and_guest_contract() {
    let base_url = env::var("STADTCONNECT_TEST_DATABASE_URL").unwrap();
    let bootstrap = admin_pool(&base_url).await;
    sqlx::query("CREATE DATABASE s14_upgrade_test")
        .execute(&bootstrap)
        .await
        .unwrap();
    let (prefix, _) = base_url.rsplit_once('/').unwrap();
    let url = format!("{prefix}/s14_upgrade_test?sslmode=disable");
    let migrator_password = env::var("STADTCONNECT_MIGRATOR_PASSWORD").unwrap();
    let app_password = env::var("STADTCONNECT_APP_PASSWORD").unwrap();
    provision(&url, &migrator_password, &app_password)
        .await
        .unwrap();
    let migrator_url = role_url(&url, "stadtconnect_migrator", &migrator_password);
    let mut legacy_connection = sqlx::PgConnection::connect_with(&options(&migrator_url).unwrap())
        .await
        .unwrap();
    legacy_connection
        .execute("SET ROLE stadtconnect_owner")
        .await
        .unwrap();
    let legacy = Migrator {
        migrations: Cow::Borrowed(&MIGRATOR.migrations[..5]),
        ..Migrator::DEFAULT
    };
    legacy.run_direct(&mut legacy_connection).await.unwrap();
    assert_eq!(
        init::seed_places(&mut legacy_connection, CATALOG)
            .await
            .unwrap(),
        25
    );
    legacy_connection.close().await.unwrap();

    let admin = admin_pool(&url).await;
    let snapshot = || {
        sqlx::query_as::<_, (Value, Value, Value, Value, Value, Value)>(
        "SELECT (SELECT jsonb_agg(p ORDER BY id) FROM places p),
                (SELECT jsonb_agg(m ORDER BY version) FROM _sqlx_migrations m WHERE version <= 5),
                (SELECT jsonb_agg(u ORDER BY id) FROM users u),
                (SELECT jsonb_agg(s ORDER BY id) FROM sessions s),
                (SELECT jsonb_agg(t ORDER BY token_hash) FROM session_access_tokens t),
                (SELECT jsonb_agg(b ORDER BY scope, key_digest, window_started_at) FROM rate_limit_buckets b)"
    ).fetch_one(&admin)
    };
    for (id, name, email) in [
        (10, "Synthetischer Host", "s14host@stud.th-mannheim.de"),
        (11, "Private Teilnahme", "s14guest@stud.th-mannheim.de"),
    ] {
        sqlx::query(
            "INSERT INTO users VALUES ($1, $2, $3, '2000-01-01', 'synthetic-hash', '2026-01-01')",
        )
        .bind(Uuid::from_u128(id))
        .bind(name)
        .bind(email)
        .execute(&admin)
        .await
        .unwrap();
    }
    sqlx::raw_sql("INSERT INTO sessions VALUES ('00000000-0000-0000-0000-000000000010',
        '00000000-0000-0000-0000-00000000000a', decode(repeat('00', 32), 'hex'), '2026-01-01', '2026-01-02');
        INSERT INTO session_access_tokens VALUES (decode(repeat('01', 32), 'hex'),
        '00000000-0000-0000-0000-000000000010', '2026-01-01', '2026-01-01 00:10Z');
        INSERT INTO rate_limit_buckets VALUES ('login-global', decode(repeat('00', 32), 'hex'),
        '2026-01-01 00:00Z', '2026-01-01 00:01Z', 1);")
        .execute(&admin).await.unwrap();
    let before = snapshot().await.unwrap();
    let mut legacy_connection = sqlx::PgConnection::connect_with(&options(&migrator_url).unwrap())
        .await
        .unwrap();
    legacy_connection
        .execute("SET ROLE stadtconnect_owner")
        .await
        .unwrap();
    let s14 = Migrator {
        migrations: Cow::Borrowed(&MIGRATOR.migrations[..7]),
        ..Migrator::DEFAULT
    };
    s14.run_direct(&mut legacy_connection).await.unwrap();
    legacy_connection.close().await.unwrap();
    assert_eq!(snapshot().await.unwrap(), before);

    let mut fixture = admin.begin().await.unwrap();
    for (id, time, capacity, study) in [
        (1, "2026-10-25T00:30:00.123456Z", 2, false),
        (2, "2026-10-25T00:30:00.123456Z", 50, false),
        (3, "2026-10-25T01:30:00Z", 2, true),
        (4, "2026-10-25T23:00:00Z", 2, false),
        (5, "2026-10-24T22:00:00Z", 2, false),
        (6, "2026-10-24T21:59:59Z", 2, false),
    ] {
        insert_meetup(&mut fixture, id, time, capacity, study)
            .await
            .unwrap();
        participation(&mut fixture, id, 10).await.unwrap();
    }
    participation(&mut fixture, 1, 11).await.unwrap();
    fixture.commit().await.unwrap();

    let s14_snapshot = || {
        sqlx::query_as::<_, (Value, Value, Value)>(
            "SELECT (SELECT jsonb_agg(m ORDER BY id) FROM meetups m),
                    (SELECT jsonb_agg(p ORDER BY meetup_id, user_id) FROM participations p),
                    (SELECT jsonb_agg(m ORDER BY version) FROM _sqlx_migrations m WHERE version <= 7)"
        ).fetch_one(&admin)
    };
    let before_s15 = s14_snapshot().await.unwrap();
    assert_eq!(migrate(&migrator_url).await.unwrap(), 0);
    assert_eq!(migrate(&migrator_url).await.unwrap(), 0);
    assert_eq!(snapshot().await.unwrap(), before);
    assert_eq!(s14_snapshot().await.unwrap(), before_s15);
    let versions: Vec<i64> =
        sqlx::query_scalar("SELECT version FROM _sqlx_migrations WHERE success ORDER BY version")
            .fetch_all(&admin)
            .await
            .unwrap();
    assert_eq!(versions, [1, 2, 3, 4, 5, 6, 7, 8]);

    let pool = connect_app(&role_url(&url, "stadtconnect_app", &app_password))
        .await
        .unwrap();
    assert!(is_ready(&pool).await);
    for query in [
        "SELECT created_at FROM meetups",
        "UPDATE meetups SET title = 'Probe'",
        "UPDATE meetups SET max_participants = 50",
        "TRUNCATE participations",
        "UPDATE participations SET joined_at = now()",
        "DELETE FROM meetups",
        "TRUNCATE meetups, participations",
        "SELECT birth_date FROM users",
        "UPDATE places SET categories = ARRAY['Bibliotheken']",
        "SELECT * FROM _sqlx_migrations",
    ] {
        sqlstate(
            sqlx::query(query).execute(&pool).await.unwrap_err(),
            "42501",
        );
    }
    assert_constraints(&admin).await;

    let limiter = PostgresRateLimiter::new(pool.clone(), [4; 32], TEST_REGISTRATION_LIMITS);
    let app = http::with_public_meetups(
        creation::routes(&pool, &limiter),
        PublicMeetups::new(PostgresMeetups::new(pool.clone()), FixedClock),
        limiter.clone(),
        RegistrationHttpConfig::new("http://127.0.0.1:8000".into(), None),
    );
    assert_guest_contract(&app).await;
    creation::assert_creation_contract(&app, &admin, &pool).await;
    // Das gezielt ausgeschöpfte S1.5-Schreibfenster wirkt im nächsten Testfall nicht fort.
    sqlx::query("DELETE FROM rate_limit_buckets WHERE scope = 'meetup-write-account'")
        .execute(&admin)
        .await
        .unwrap();
    let second_pool = connect_app(&role_url(&url, "stadtconnect_app", &app_password))
        .await
        .unwrap();
    participations::assert_participation_contract(&admin, &pool, &second_pool, &limiter).await;
    // Ein bereits ausgeschöpftes Clientbudget greift für GET und HEAD, auch über getrennte Adapter.
    sqlx::query(
        "INSERT INTO rate_limit_buckets (scope, key_digest, window_started_at, expires_at, used)
         SELECT bucket.scope, bucket.key_digest, window_start, window_start + interval '1 minute', 120
         FROM (SELECT scope, key_digest FROM rate_limit_buckets WHERE scope = 'meetup-read-client' LIMIT 1) bucket
         CROSS JOIN date_bin(interval '1 minute', statement_timestamp(), TIMESTAMPTZ '2000-01-01') window_now
         CROSS JOIN generate_series(window_now, window_now + interval '1 minute', interval '1 minute') window_start
         ON CONFLICT (scope, key_digest, window_started_at) DO UPDATE SET used = EXCLUDED.used",
    )
    .execute(&admin)
    .await
    .unwrap();
    assert_eq!(
        request(
            &app,
            Method::GET,
            "/api/meetups",
            StatusCode::TOO_MANY_REQUESTS
        )
        .await["code"],
        "RATE_LIMITED"
    );
    assert!(matches!(
        limiter.admit_guest_read("192.0.2.1".parse().unwrap()).await,
        Err(stadtconnect_core::ports::accounts::RateLimitError::Limited { .. })
    ));
}

async fn assert_constraints(admin: &PgPool) {
    let mut tx = admin.begin().await.unwrap();
    insert_meetup(&mut tx, 99, "2026-10-25T00:00:00Z", 2, false)
        .await
        .unwrap();
    sqlstate(tx.commit().await.unwrap_err(), "23503");
    for capacity in [1, 51] {
        let mut tx = admin.begin().await.unwrap();
        sqlstate(
            insert_meetup(&mut tx, 99, "2026-10-25T00:00:00Z", capacity, false)
                .await
                .unwrap_err(),
            "23514",
        );
    }
    for (assignment, state) in [
        ("ends_at = starts_at", "23514"),
        ("created_at = starts_at", "23514"),
        ("starts_at = 'infinity'", "23514"),
        ("level = NULL", "23514"),
        ("topic = 'falsch'", "23514"),
        ("place_id = 'unbekannt'", "23503"),
        ("title = ''", "23514"),
    ] {
        let mut tx = admin.begin().await.unwrap();
        insert_meetup(&mut tx, 99, "2026-10-25T00:00:00Z", 2, false)
            .await
            .unwrap();
        let statement = format!("UPDATE meetups SET {assignment}");
        sqlstate(
            sqlx::query(&statement).execute(&mut *tx).await.unwrap_err(),
            state,
        );
    }
    let mut tx = admin.begin().await.unwrap();
    insert_meetup(&mut tx, 99, "2026-10-25T00:00:00Z", 2, false)
        .await
        .unwrap();
    participation(&mut tx, 99, 10).await.unwrap();
    sqlstate(participation(&mut tx, 99, 10).await.unwrap_err(), "23505");
    tx.rollback().await.unwrap();
    let mut tx = admin.begin().await.unwrap();
    insert_meetup(&mut tx, 99, "2026-10-25T00:00:00Z", 2, false)
        .await
        .unwrap();
    participation(&mut tx, 99, 10).await.unwrap();
    sqlx::query("DELETE FROM participations")
        .execute(&mut *tx)
        .await
        .unwrap();
    sqlstate(tx.commit().await.unwrap_err(), "23503");
}

async fn assert_guest_contract(app: &Router) {
    let spec: Value =
        yaml_serde::from_str(include_str!("../../../../../../doc/current/openapi.yaml")).unwrap();
    for route in ["/api/meetups", "/api/meetups/{id}"] {
        let operation = &spec["paths"][route];
        assert_eq!(
            operation
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            if route.ends_with('}') {
                vec!["get", "head", "parameters"]
            } else {
                vec!["get", "head", "post"]
            }
        );
        assert!(
            operation["head"]["responses"]["200"]
                .get("content")
                .is_none()
        );
    }
    let filter = "/api/meetups?type=sport&category=Basketballpl%C3%A4tze&district=Lindenhof&date=2026-10-25&today=true&limit=1";
    let first = request(app, Method::GET, filter, StatusCode::OK).await;
    let item = &first["items"][0];
    assert_eq!(item["id"], FIRST.rsplit('/').next().unwrap());
    assert_eq!(item["availablePlaces"], 0);
    assert_eq!(item["startsAt"], "2026-10-25T00:30:00.123456Z");
    assert_eq!(item["endsAt"], Value::Null);
    let second = request(
        app,
        Method::GET,
        &format!("{filter}&cursor={}", first["nextCursor"].as_str().unwrap()),
        StatusCode::OK,
    )
    .await;
    assert_eq!(second["items"][0]["id"], Uuid::from_u128(2).to_string());
    assert_eq!(second["items"][0]["availablePlaces"], 49);
    assert_eq!(second["nextCursor"], Value::Null);
    let all = request(app, Method::GET, "/api/meetups?today=false", StatusCode::OK).await;
    assert_eq!(all["items"].as_array().unwrap().len(), 4);
    let today = request(app, Method::GET, "/api/meetups?today=true", StatusCode::OK).await;
    assert_eq!(today["items"].as_array().unwrap().len(), 3);
    assert_eq!(
        request(
            app,
            Method::GET,
            "/api/meetups?district=Rheinau",
            StatusCode::OK
        )
        .await,
        json!({"items": [], "nextCursor": null})
    );
    let sport = request(app, Method::GET, FIRST, StatusCode::OK).await;
    let study = request(app, Method::GET, STUDY, StatusCode::OK).await;
    assert_eq!(sport["level"], "all");
    assert_eq!(sport["topic"], Value::Null);
    assert_eq!(study["level"], Value::Null);
    assert_eq!(study["topic"], "Analysis");
    assert_eq!(study["endsAt"], "2026-10-26T00:00:00.000000Z");
    assert_eq!(sport["host"], json!({"displayName": "Synthetischer Host"}));
    assert_eq!(sport["title"], "<Treffen>");
    assert_eq!(sport["meetingPoint"], "Eingang");
    assert_eq!(sport["availablePlaces"], 0);
    let schemas = &spec["components"]["schemas"];
    let mut keys = schemas["MeetupSummaryFields"]["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect::<Vec<_>>();
    keys.sort();
    assert_eq!(
        item.as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<Vec<_>>(),
        keys
    );
    keys.extend(
        schemas["MeetupDetail"]["properties"]
            .as_object()
            .unwrap()
            .keys()
            .cloned(),
    );
    keys.sort();
    for detail in [&sport, &study] {
        assert_eq!(
            detail
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<_>>(),
            keys
        );
        assert_eq!(
            detail["place"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["district", "id", "name"]
        );
        assert_eq!(
            detail["host"]
                .as_object()
                .unwrap()
                .keys()
                .collect::<Vec<_>>(),
            ["displayName"]
        );
    }

    request(app, Method::HEAD, filter, StatusCode::OK).await;
    request(app, Method::GET, PAST, StatusCode::OK).await;
    request(app, Method::HEAD, PAST, StatusCode::OK).await;
    for query in [
        "type=wrong",
        "category=wrong",
        "district=wrong",
        "date=2100-02-29",
        "today=yes",
        "today=true&date=2026-10-24",
        "type=sport&type=study",
        "limit=0",
        "limit=101",
        "extra=1",
        "cursor=a",
        "cursor=",
        "category=%27%20OR%201%3D1",
    ] {
        request(
            app,
            Method::GET,
            &format!("/api/meetups?{query}"),
            StatusCode::BAD_REQUEST,
        )
        .await;
    }
    for invalid in [
        "/api/meetups/wrong",
        "/api/meetups/%FF",
        "/api/meetups/00000000000000000000000000000001",
        "/api/meetups/00000000-0000-0000-0000-00000000000A",
    ] {
        request(app, Method::GET, invalid, StatusCode::BAD_REQUEST).await;
    }
    request(
        app,
        Method::HEAD,
        "/api/meetups?limit=0",
        StatusCode::BAD_REQUEST,
    )
    .await;
    request(
        app,
        Method::GET,
        &format!("{FIRST}?limit=2"),
        StatusCode::BAD_REQUEST,
    )
    .await;
    let missing = "/api/meetups/00000000-0000-0000-0000-000000000099";
    assert_eq!(
        request(app, Method::GET, missing, StatusCode::NOT_FOUND).await["code"],
        "MEETUP_NOT_FOUND"
    );
    request(app, Method::HEAD, missing, StatusCode::NOT_FOUND).await;
    request(app, Method::POST, FIRST, StatusCode::METHOD_NOT_ALLOWED).await;
}
