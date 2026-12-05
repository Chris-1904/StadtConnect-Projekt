use std::{borrow::Cow, env, net::SocketAddr};

use chrono::{DateTime, Utc};

use axum::{
    Router,
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Request, StatusCode, header},
};
use serde_json::json;
use sqlx::Connection;

use stadtconnect_core::{
    application::{ListCatalogPlaces, accounts::RegisterUniversityAccount},
    domain::accounts::{UNIVERSITY_DOMAINS, UniversityDomains},
    ports::time::Clock,
};
use tower::ServiceExt;

use super::*;
use crate::{crypto::Argon2id, http};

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
    let migrator_password = env::var("STADTCONNECT_MIGRATOR_PASSWORD").unwrap();
    let app_password = env::var("STADTCONNECT_APP_PASSWORD").unwrap();
    let admin = admin_pool(&url).await;
    let app_url = role_url(&url, "stadtconnect_app", &app_password);
    let migrator_url = role_url(&url, "stadtconnect_migrator", &migrator_password);
    assert!(matches!(connect_app(&url).await, Err(InitError::Role)));
    assert!(matches!(
        connect_app(&app_url).await,
        Err(InitError::Connect)
    ));

    let legacy = places_router(&admin);
    assert_eq!(
        get_places(&legacy, StatusCode::INTERNAL_SERVER_ERROR).await,
        json!({"error": "places_read_failed"})
    );
    let foundation = Migrator {
        migrations: Cow::Borrowed(&MIGRATOR.migrations[..1]),
        ..Migrator::DEFAULT
    };
    foundation.run(&admin).await.unwrap();
    let mut invalid: Value = serde_json::from_str(CATALOG).unwrap();
    invalid["items"][0]["lat"] = json!(91);
    assert_eq!(
        init::seed_places(&admin, &invalid.to_string()).await,
        Err(InitError::Seed)
    );
    assert_eq!(get_places(&legacy, StatusCode::OK).await, json!([]));
    assert_eq!(init::seed_places(&admin, CATALOG).await.unwrap(), 25);
    let before_places = get_places(&legacy, StatusCode::OK).await;
    let before_history = history_v1(&admin).await;

    let (first, second) = tokio::join!(
        provision(&url, &migrator_password, &app_password),
        provision(&url, &migrator_password, &app_password)
    );
    first.unwrap();
    second.unwrap();
    let pool = connect_app(&app_url).await.unwrap();
    let app = places_router(&pool);
    assert_eq!(
        readiness_status(&app).await,
        StatusCode::SERVICE_UNAVAILABLE
    );

    let (first, second) = tokio::join!(migrate(&migrator_url), migrate(&migrator_url));
    assert_eq!(first.unwrap(), 0);
    assert_eq!(second.unwrap(), 0);
    let (again, overlapping) = tokio::join!(
        provision(&url, &migrator_password, &app_password),
        migrate(&migrator_url)
    );
    again.unwrap();
    assert_eq!(overlapping.unwrap(), 0);

    assert_eq!(history_v1(&admin).await, before_history);
    assert_eq!(get_places(&app, StatusCode::OK).await, before_places);
    assert_eq!(readiness_status(&app).await, StatusCode::OK);
    let migrations: Vec<(i64, bool)> =
        sqlx::query_as("SELECT version, success FROM _sqlx_migrations ORDER BY version")
            .fetch_all(&admin)
            .await
            .unwrap();
    assert_eq!(
        migrations,
        [
            (1, true),
            (2, true),
            (3, true),
            (4, true),
            (5, true),
            (6, true),
            (7, true),
            (8, true)
        ]
    );
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT tablename::text FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename",
    )
    .fetch_all(&admin)
    .await
    .unwrap();
    assert_eq!(
        tables,
        [
            "_sqlx_migrations",
            "meetups",
            "participations",
            "places",
            "rate_limit_buckets",
            "session_access_tokens",
            "sessions",
            "users"
        ]
    );
    let isolation: String = sqlx::query_scalar("SHOW transaction_isolation")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(isolation, "read committed");
    assert_privileges(&url, &pool, &migrator_url, &admin).await;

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
        .execute(&admin)
        .await
        .unwrap();
    let payload = get_places(&app, StatusCode::OK).await;
    assert_eq!(payload.as_array().unwrap().len(), 24);
    assert_eq!(
        readiness_status(&app).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
    assert_eq!(migrate(&migrator_url).await.unwrap(), 1);
    assert_eq!(get_places(&app, StatusCode::OK).await, json!(expected));
    assert_eq!(migrate(&migrator_url).await.unwrap(), 0);

    assert_registration(&admin, &app_url).await;
    assert_fresh_database(&url, &admin, &migrator_password, &app_password).await;
    assert_auth_limit_boundaries(&pool).await;
    sessions::tests::assert_sessions(&admin, &app_url).await;
    assert_s12_upgrade(&url, &admin, &migrator_password, &app_password).await;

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
}

pub(super) async fn admin_pool(url: &str) -> PgPool {
    PgPoolOptions::new()
        .connect_with(options(url).unwrap())
        .await
        .unwrap()
}

pub(super) fn role_url(url: &str, user: &str, password: &str) -> String {
    let (scheme, address) = url.split_once("://").unwrap();
    let (_, address) = address.split_once('@').unwrap();
    format!("{scheme}://{user}:{password}@{address}")
}

fn places_router(pool: &PgPool) -> Router {
    let ready_pool = pool.clone();
    http::router(
        ListCatalogPlaces::new(PostgresPlaces::new(pool.clone())),
        move || {
            let pool = ready_pool.clone();
            async move { is_ready(&pool).await }
        },
    )
}

async fn history_v1(pool: &PgPool) -> Value {
    sqlx::query_scalar(
        "SELECT to_jsonb(history) FROM _sqlx_migrations AS history WHERE version = 1",
    )
    .fetch_one(pool)
    .await
    .unwrap()
}

async fn assert_privileges(admin_url: &str, app: &PgPool, migrator_url: &str, admin: &PgPool) {
    for statement in [
        "SET ROLE stadtconnect_owner",
        "SET ROLE stadtconnect_migrator",
        "CREATE ROLE forbidden_test_role",
        "CREATE DATABASE forbidden_test_database",
        "GRANT stadtconnect_migrator TO stadtconnect_app",
        "CREATE SCHEMA forbidden_test_schema",
        "CREATE TABLE forbidden_test_table (id int)",
        "CREATE TEMP TABLE forbidden_test_table (id int)",
        "ALTER TABLE places ADD COLUMN forbidden_test_column int",
        "ALTER TABLE users ADD COLUMN forbidden_test_column int",
        "DROP TABLE users",
        "TRUNCATE users",
        "SELECT * FROM _sqlx_migrations",
        "SELECT * FROM users",
        "SELECT birth_date FROM users",
        "SELECT created_at FROM users",
        "UPDATE users SET email_normalized = 'synthetic' WHERE false",
        "UPDATE sessions SET created_at = now() WHERE false",
        "UPDATE sessions SET restore_token_hash = ''::bytea WHERE false",
        "UPDATE session_access_tokens SET expires_at = now() WHERE false",
        "TRUNCATE sessions, session_access_tokens",
        "DELETE FROM users WHERE false",
        "UPDATE places SET name = 'synthetic' WHERE false",
        "INSERT INTO places (id) SELECT 'synthetic' WHERE false",
        "DELETE FROM places WHERE false",
        "UPDATE rate_limit_buckets SET expires_at = now() WHERE false",
        "GRANT SELECT ON users TO PUBLIC",
    ] {
        let result = sqlx::query(statement).execute(app).await;
        // PostgreSQL liefert für GRANT ohne Rechte eine Warnung und keinen Grant.
        if statement.starts_with("GRANT SELECT") {
            assert!(result.is_ok());
            let leaked: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT FROM aclexplode((SELECT relacl FROM pg_class WHERE oid = 'users'::regclass)) WHERE grantee = 0)"
            ).fetch_one(admin).await.unwrap();
            assert!(!leaked);
        } else {
            assert_eq!(
                result
                    .unwrap_err()
                    .as_database_error()
                    .unwrap()
                    .code()
                    .as_deref(),
                Some("42501"),
                "{statement}"
            );
        }
    }

    let owner = role_url(admin_url, "stadtconnect_owner", "synthetic-unusable");
    assert!(
        sqlx::PgConnection::connect_with(&options(&owner).unwrap())
            .await
            .is_err()
    );
    let owner_login: bool =
        sqlx::query_scalar("SELECT rolcanlogin FROM pg_roles WHERE rolname = 'stadtconnect_owner'")
            .fetch_one(admin)
            .await
            .unwrap();
    assert!(!owner_login);
    let owners: Vec<String> = sqlx::query_scalar(
        "SELECT tableowner::text FROM pg_tables WHERE schemaname = 'public' ORDER BY tablename",
    )
    .fetch_all(admin)
    .await
    .unwrap();
    assert_eq!(owners, ["stadtconnect_owner"; 6]);
    let migrator = admin_pool(migrator_url).await;
    assert!(
        sqlx::query("SELECT * FROM _sqlx_migrations")
            .execute(&migrator)
            .await
            .is_err()
    );
    assert!(!is_ready(&migrator).await);
    assert!(!is_ready(admin).await);

    sqlx::query("REVOKE INSERT ON users FROM stadtconnect_app")
        .execute(admin)
        .await
        .unwrap();
    assert!(!is_ready(app).await);
    assert_eq!(migrate(migrator_url).await.unwrap(), 0);
    assert!(is_ready(app).await);
}

async fn assert_fresh_database(
    url: &str,
    admin: &PgPool,
    migrator_password: &str,
    app_password: &str,
) {
    sqlx::query("CREATE DATABASE s12_fresh_test")
        .execute(admin)
        .await
        .unwrap();
    let (prefix, _) = url.rsplit_once('/').unwrap();
    let url = format!("{prefix}/s12_fresh_test?sslmode=disable");
    let clean_admin = admin_pool(&url).await;
    provision(&url, migrator_password, app_password)
        .await
        .unwrap();
    let migrator_url = role_url(&url, "stadtconnect_migrator", migrator_password);
    let (left, right) = tokio::join!(migrate(&migrator_url), migrate(&migrator_url));
    let mut counts = [left.unwrap(), right.unwrap()];
    counts.sort_unstable();
    assert_eq!(counts, [0, 25]);
    let fresh_app = connect_app(&role_url(&url, "stadtconnect_app", app_password))
        .await
        .unwrap();
    assert!(is_ready(&fresh_app).await);
    let total: (i64, i64) =
        sqlx::query_as("SELECT (SELECT count(*) FROM users), (SELECT count(*) FROM places)")
            .fetch_one(&clean_admin)
            .await
            .unwrap();
    assert_eq!(total, (0, 25));
    sqlx::query("UPDATE _sqlx_migrations SET checksum = decode('ff', 'hex') WHERE version = 1")
        .execute(&clean_admin)
        .await
        .unwrap();
    assert_eq!(migrate(&migrator_url).await, Err(InitError::Migrate));
}

async fn readiness_status(app: &Router) -> StatusCode {
    app.clone()
        .oneshot(Request::get("/ready").body(Body::empty()).unwrap())
        .await
        .unwrap()
        .status()
}

async fn assert_auth_limit_boundaries(pool: &PgPool) {
    use chrono::TimeDelta;
    let start: DateTime<Utc> = "2026-03-29T00:45:00Z".parse().unwrap();
    for (scope, seconds) in [("login-email", 900), ("restore-session", 60)] {
        let reserve = |at: DateTime<Utc>| {
            sqlx::query_scalar::<_, i64>(include_str!("reserve_rate_limit.sql"))
                .bind(scope)
                .bind([0x5d_u8; 32].as_slice())
                .bind(seconds as f64)
                .bind(1)
                .bind(at)
                .fetch_one(pool)
        };
        let end = start + TimeDelta::seconds(seconds);
        assert_eq!(reserve(start).await.unwrap(), 0);
        assert_eq!(reserve(start).await.unwrap(), seconds);
        assert_eq!(reserve(end - TimeDelta::microseconds(1)).await.unwrap(), 1);
        assert_eq!(reserve(end).await.unwrap(), 0);
    }
}

async fn assert_s12_upgrade(
    url: &str,
    admin: &PgPool,
    migrator_password: &str,
    app_password: &str,
) {
    use stadtconnect_core::{domain::accounts::Password, ports::accounts::PasswordHasher};
    use zeroize::Zeroizing;
    sqlx::query("CREATE DATABASE s13_upgrade_test")
        .execute(admin)
        .await
        .unwrap();
    let (prefix, _) = url.rsplit_once('/').unwrap();
    let url = format!("{prefix}/s13_upgrade_test?sslmode=disable");
    provision(&url, migrator_password, app_password)
        .await
        .unwrap();
    let legacy = Migrator {
        migrations: Cow::Borrowed(&MIGRATOR.migrations[..3]),
        ..Migrator::DEFAULT
    };
    let migrator_url = role_url(&url, "stadtconnect_migrator", migrator_password);
    let mut migration = sqlx::PgConnection::connect_with(&options(&migrator_url).unwrap())
        .await
        .unwrap();
    sqlx::query("SET ROLE stadtconnect_owner")
        .execute(&mut migration)
        .await
        .unwrap();
    legacy.run_direct(&mut migration).await.unwrap();
    init::seed_places(&mut migration, CATALOG).await.unwrap();
    let old = admin_pool(&url).await;
    let history = || {
        sqlx::query_scalar::<_, Value>(
            "SELECT to_jsonb(m) FROM _sqlx_migrations m WHERE version <= 3 ORDER BY version",
        )
        .fetch_all(&old)
    };
    let before = history().await.unwrap();
    let password = "synthetic before migration";
    let phc = Argon2id::new()
        .hash(Password::validate(Zeroizing::new(password.into())).unwrap())
        .await
        .unwrap();
    let user = uuid::Uuid::new_v4();
    sqlx::query("INSERT INTO users VALUES ($1, 'S1.2 Probe', 'upgrade@stud.hs-mannheim.de', DATE '2000-02-29', $2, now())")
        .bind(user).bind(phc.as_str()).execute(&old).await.unwrap();
    assert_eq!(migrate(&migrator_url).await.unwrap(), 0);
    assert_eq!(history().await.unwrap(), before);
    let pool = connect_app(&role_url(&url, "stadtconnect_app", app_password))
        .await
        .unwrap();
    assert!(is_ready(&pool).await);
    sessions::tests::assert_upgraded_account_login(pool.clone(), Some(user), password).await;
    sqlx::query("UPDATE users SET password_hash = replace(password_hash, 'm=19456,t=2,p=1', 'p=1,t=2,m=19456') WHERE id = $1")
        .bind(user).execute(&old).await.unwrap();
    sessions::tests::assert_upgraded_account_login(pool.clone(), Some(user), password).await;
    let replacement: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id = $1")
        .bind(user)
        .fetch_one(&old)
        .await
        .unwrap();
    assert!(replacement.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
    assert!(replacement != phc.as_str());
    for malformed in [
        replacement.replace("p=1", "keyid=AA"),
        replacement.replace("m=19456", "m=4294967295"),
        "x".repeat(4096),
    ] {
        sqlx::query("UPDATE users SET password_hash = $1 WHERE id = $2")
            .bind(malformed)
            .bind(user)
            .execute(&old)
            .await
            .unwrap();
        sessions::tests::assert_upgraded_account_login(pool.clone(), None, password).await;
    }
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM sessions WHERE user_id = $1")
        .bind(user)
        .fetch_one(&old)
        .await
        .unwrap();
    assert_eq!(count, 2);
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

struct FixedClock;

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        "2026-02-28T23:00:00Z".parse().unwrap()
    }
}

fn registration_router(pool: &PgPool, limits: RegistrationLimits) -> Router {
    http::router_with_registration(
        ListCatalogPlaces::new(PostgresPlaces::new(pool.clone())),
        || async { true },
        RegisterUniversityAccount::new(
            PostgresAccounts::new(pool.clone()),
            Argon2id::new(),
            PostgresRateLimiter::new(pool.clone(), [21; 32], limits),
            FixedClock,
            UniversityDomains::parse(&UNIVERSITY_DOMAINS.join(",")).unwrap(),
        ),
        http::RegistrationHttpConfig::new("http://127.0.0.1:8000".into(), None),
    )
}

async fn register(
    app: &Router,
    email: &str,
    peer: &str,
    birth_date: &str,
) -> (StatusCode, Value, Option<u64>) {
    let request = Request::post("/api/auth/register")
        .header("origin", "http://127.0.0.1:8000")
        .header("x-stadtconnect-intent", "same-origin")
        .header("x-forwarded-for", "198.51.100.245")
        .header(header::CONTENT_TYPE, "application/json")
        .extension(ConnectInfo(peer.parse::<SocketAddr>().unwrap()))
        .body(Body::from(
            json!({
                "displayName": "  Synthetischer Name ",
                "email": email,
                "birthDate": birth_date,
                "password": " test-passphrase 🐈 "
            })
            .to_string(),
        ))
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(!response.headers().contains_key(header::SET_COOKIE));
    let retry = response
        .headers()
        .get(header::RETRY_AFTER)
        .map(|value| value.to_str().unwrap().parse::<u64>().unwrap());
    let content_type = if status == StatusCode::CREATED {
        "application/json"
    } else {
        "application/problem+json"
    };
    assert_eq!(response.headers()[header::CONTENT_TYPE], content_type);
    let id = response.headers()["x-request-id"]
        .to_str()
        .unwrap()
        .to_owned();
    let payload: Value =
        serde_json::from_slice(&to_bytes(response.into_body(), 8192).await.unwrap()).unwrap();
    for private in [
        email,
        birth_date,
        "test-passphrase",
        "$argon2id$",
        "198.51.100.245",
    ] {
        assert!(!payload.to_string().contains(private));
    }
    if status != StatusCode::CREATED {
        assert_eq!(payload["requestId"], id);
        assert_eq!(payload["status"], status.as_u16());
    }
    (status, payload, retry)
}

async fn assert_registration(admin: &PgPool, app_url: &str) {
    let pool_a = connect_app(app_url).await.unwrap();
    let pool_b = connect_app(app_url).await.unwrap();
    let mut limits = RegistrationLimits {
        global_per_minute: 30,
        clients_per_hour: 5,
        emails_per_hour: 3,
    };
    let a = registration_router(&pool_a, limits);
    let b = registration_router(&pool_b, limits);
    let (a_pid, b_pid) = tokio::join!(
        sqlx::query_scalar::<_, i32>("SELECT pg_backend_pid()").fetch_one(&pool_a),
        sqlx::query_scalar::<_, i32>("SELECT pg_backend_pid()").fetch_one(&pool_b),
    );
    assert_ne!(a_pid.unwrap(), b_pid.unwrap());

    let (first, second) = tokio::join!(
        register(
            &a,
            " Race.Test+Tag@STUD.TH-MANNHEIM.DE ",
            "192.0.2.1:1000",
            "2008-02-29"
        ),
        register(
            &b,
            "race.test+tag@stud.th-mannheim.de",
            "192.0.2.2:1000",
            "2008-02-29"
        ),
    );
    let (success, conflict) = if first.0 == StatusCode::CREATED {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(success.0, StatusCode::CREATED);
    assert_eq!(success.1.as_object().unwrap().len(), 3);
    assert_eq!(success.1["displayName"], "Synthetischer Name");
    assert_eq!(success.1["createdAt"], "2026-02-28T23:00:00.000000Z");
    assert_eq!(conflict.0, StatusCode::CONFLICT);
    assert_eq!(conflict.1["code"], "EMAIL_ALREADY_REGISTERED");
    let records: Vec<(uuid::Uuid, String, chrono::NaiveDate, String)> =
        sqlx::query_as("SELECT id, email_normalized, birth_date, password_hash FROM users")
            .fetch_all(admin)
            .await
            .unwrap();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].0.to_string(), success.1["id"]);
    assert_eq!(records[0].1, "race.test+tag@stud.th-mannheim.de");
    assert_eq!(records[0].2.to_string(), "2008-02-29");
    assert!(records[0].3.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"));
    assert!(!records[0].3.contains("test-passphrase"));

    let duplicate = register(
        &a,
        "RACE.TEST+tag@stud.th-mannheim.de",
        "192.0.2.3:1000",
        "2008-02-29",
    )
    .await;
    assert_eq!(duplicate.0, StatusCode::CONFLICT);
    let limited = register(
        &b,
        "race.test+TAG@stud.th-mannheim.de",
        "192.0.2.4:1000",
        "2008-02-29",
    )
    .await;
    assert_eq!(limited.0, StatusCode::TOO_MANY_REQUESTS);
    assert!((1..=3600).contains(&limited.2.unwrap()));
    for email in [
        "race.test@stud.th-mannheim.de",
        "second@stud.hs-mannheim.de",
    ] {
        assert_eq!(
            register(&b, email, "192.0.2.5:1000", "2008-02-29").await.0,
            StatusCode::CREATED
        );
    }
    let distinct_hashes: i64 =
        sqlx::query_scalar("SELECT count(DISTINCT password_hash) FROM users")
            .fetch_one(admin)
            .await
            .unwrap();
    assert_eq!(distinct_hashes, 3);

    for index in 0..6 {
        let instance = if index % 2 == 0 { &a } else { &b };
        let email = format!("client-{index}@stud.hs-mannheim.de");
        let peer = format!("192.0.2.9:{}", 2000 + index);
        let (status, body, retry) = register(instance, &email, &peer, "2026-02-29").await;
        if index < 5 {
            assert_eq!(status, StatusCode::BAD_REQUEST);
            assert_eq!(body["errors"][0]["field"], "/birthDate");
        } else {
            assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
            assert!((1..=3600).contains(&retry.unwrap()));
        }
    }

    let restarted_pool = connect_app(app_url).await.unwrap();
    let restarted = registration_router(&restarted_pool, limits);
    assert_eq!(
        register(
            &restarted,
            "restart@stud.hs-mannheim.de",
            "[::ffff:192.0.2.9]:6000",
            "2000-02-29"
        )
        .await
        .0,
        StatusCode::TOO_MANY_REQUESTS
    );

    let buckets: Vec<(String, Vec<u8>, i32)> =
        sqlx::query_as("SELECT scope, key_digest, used FROM rate_limit_buckets")
            .fetch_all(admin)
            .await
            .unwrap();
    assert!(
        buckets
            .iter()
            .all(|(scope, digest, used)| scope.starts_with("register-")
                && digest.len() == 32
                && *used > 0)
    );
    assert!(buckets.iter().all(|(_, digest, _)| {
        !digest
            .windows("192.0.2.9".len())
            .any(|part| part == b"192.0.2.9")
            && !digest.windows(9).any(|part| part == b"race.test")
    }));

    sqlx::query(
        "UPDATE rate_limit_buckets SET window_started_at = now() - interval '2 hours',
                 expires_at = now() - interval '1 hour' WHERE scope = 'register-client'",
    )
    .execute(admin)
    .await
    .unwrap();
    assert_eq!(
        register(
            &restarted,
            "restart@stud.hs-mannheim.de",
            "192.0.2.9:6001",
            "2000-02-29"
        )
        .await
        .0,
        StatusCode::CREATED
    );
    assert!(clean_expired(&pool_b).await.unwrap() >= 5);
    assert_eq!(clean_expired(&pool_a).await.unwrap(), 0);

    sqlx::query("DELETE FROM rate_limit_buckets")
        .execute(admin)
        .await
        .unwrap();
    limits.global_per_minute = 2;
    let a = registration_router(&pool_a, limits);
    let b = registration_router(&pool_b, limits);
    // Ein Test am Sekundenwechsel darf nicht zufällig zwei Minutenfenster belegen.
    let near_boundary: bool =
        sqlx::query_scalar("SELECT extract(second FROM clock_timestamp()) >= 58")
            .fetch_one(admin)
            .await
            .unwrap();
    if near_boundary {
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let (left, middle, right) = tokio::join!(
        register(
            &a,
            "global1@stud.hs-mannheim.de",
            "192.0.2.11:5000",
            "2026-02-29"
        ),
        register(
            &b,
            "global2@stud.hs-mannheim.de",
            "192.0.2.12:5000",
            "2026-02-29"
        ),
        register(
            &a,
            "global3@stud.hs-mannheim.de",
            "192.0.2.13:5000",
            "2026-02-29"
        ),
    );
    let results = [left, middle, right];
    assert_eq!(
        results
            .iter()
            .filter(|(status, _, _)| *status == StatusCode::BAD_REQUEST)
            .count(),
        2
    );
    let (_, _, retry) = results
        .iter()
        .find(|(status, _, _)| *status == StatusCode::TOO_MANY_REQUESTS)
        .unwrap();
    assert!((1..=60).contains(&retry.unwrap()));
    let client_keys: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM rate_limit_buckets WHERE scope = 'register-client'",
    )
    .fetch_one(admin)
    .await
    .unwrap();
    assert_eq!(client_keys, 2);

    pool_b.close().await;
    let failure = register(
        &b,
        "unavailable@stud.hs-mannheim.de",
        "192.0.2.12:5000",
        "2000-02-29",
    )
    .await;
    assert_eq!(failure.0, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(failure.1["code"], "SERVICE_UNAVAILABLE");
    let accounts: i64 = sqlx::query_scalar("SELECT count(*) FROM users")
        .fetch_one(admin)
        .await
        .unwrap();
    assert_eq!(accounts, 4);
}
