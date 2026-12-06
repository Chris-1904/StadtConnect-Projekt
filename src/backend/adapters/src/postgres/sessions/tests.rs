use std::sync::{Arc, Mutex};

use chrono::TimeDelta;
use stadtconnect_core::{
    application::sessions::AccountSessions,
    domain::accounts::{PasswordHash, UNIVERSITY_DOMAINS, UniversityDomains},
    ports::{
        sessions::{AuthenticateBearer, LoginInput, ManageSessions, SessionTokens},
        time::Clock,
    },
};
use zeroize::Zeroizing;

use crate::{
    crypto::{Argon2id, OpaqueTokens},
    postgres::{PostgresAccounts, RegistrationLimits, SessionLimits, connect_app},
};

use super::*;

struct ManualClock(Mutex<DateTime<Utc>>);

impl Clock for ManualClock {
    fn now(&self) -> DateTime<Utc> {
        *self.0.lock().unwrap()
    }
}

impl ManualClock {
    fn set(&self, time: DateTime<Utc>) {
        *self.0.lock().unwrap() = time;
    }
}

fn limiter(pool: &PgPool) -> PostgresRateLimiter {
    PostgresRateLimiter::new(
        pool.clone(),
        [4; 32],
        RegistrationLimits {
            clients_per_hour: 5,
            emails_per_hour: 3,
            global_per_minute: 30,
        },
    )
    .with_session_limits(SessionLimits {
        restore_sessions_per_minute: 100,
        ..SessionLimits::default()
    })
}

pub(in crate::postgres) async fn assert_upgraded_account_login(
    pool: PgPool,
    expected_user: Option<Uuid>,
    password: &str,
) {
    let limits = limiter(&pool);
    let application = AccountSessions::new(
        PostgresAccounts::new(pool.clone()),
        PostgresSessions::new(pool, limits.clone()),
        Argon2id::new(),
        OpaqueTokens,
        limits,
        UniversityDomains::parse(&UNIVERSITY_DOMAINS.join(",")).unwrap(),
    );
    let result = application
        .login(LoginInput {
            email: " UPGRADE@STUD.HS-MANNHEIM.DE ".into(),
            password: Zeroizing::new(password.into()),
        })
        .await;
    if let Some(user) = expected_user {
        let grant = result.unwrap();
        assert_eq!(grant.access.session.account.id.as_uuid(), user);
        let actor = application
            .authenticate(&grant.access.bearer)
            .await
            .unwrap();
        assert_eq!(actor.user_id().as_uuid(), user);
    } else {
        assert_eq!(result.err(), Some(AuthError::Credentials));
    }
}

async fn create(
    repository: &PostgresSessions,
    id: Uuid,
    hash: &str,
    restore: u8,
    bearer: u8,
) -> Result<Session, AuthError> {
    repository
        .create(
            Credentials {
                user_id: UserId::from_uuid(id),
                hash: PasswordHash::from_encoded(hash.into()),
            },
            None,
            RestoreDigest([restore; 32]),
            BearerDigest([bearer; 32]),
        )
        .await
}

pub(in crate::postgres) async fn assert_sessions(admin: &PgPool, app_url: &str) {
    let pool_a = connect_app(app_url).await.unwrap();
    let pool_b = connect_app(app_url).await.unwrap();
    let start = DateTime::parse_from_rfc3339("2026-03-29T00:45:00Z")
        .unwrap()
        .to_utc();
    let clock = Arc::new(ManualClock(Mutex::new(start)));
    let a = PostgresSessions {
        pool: pool_a.clone(),
        limits: limiter(&pool_a),
        clock: Some(clock.clone()),
    };
    let b = PostgresSessions {
        pool: pool_b.clone(),
        limits: limiter(&pool_b),
        clock: Some(clock.clone()),
    };
    let (id, hash) = sqlx::query_as::<_, (Uuid, String)>(
        "SELECT id, password_hash FROM users WHERE email_normalized = 'second@stud.hs-mannheim.de'",
    )
    .fetch_one(admin)
    .await
    .unwrap();
    let (one, two, three, four, five, six) = tokio::join!(
        create(&a, id, &hash, 1, 21),
        create(&b, id, &hash, 2, 22),
        create(&a, id, &hash, 3, 23),
        create(&b, id, &hash, 4, 24),
        create(&a, id, &hash, 5, 25),
        create(&b, id, &hash, 6, 26),
    );
    let results = [
        (one, 1, 21),
        (two, 2, 22),
        (three, 3, 23),
        (four, 4, 24),
        (five, 5, 25),
        (six, 6, 26),
    ];
    let mut active = Vec::new();
    for (result, restore, token) in results {
        match result {
            Ok(session) => active.push((session, restore, token)),
            Err(error) => assert_eq!(error, AuthError::SessionLimit),
        }
    }
    assert_eq!(active.len(), 5);
    assert_eq!(
        create(&b, id, &hash, 7, 27).await.err(),
        Some(AuthError::SessionLimit)
    );
    let (original, secret, token) = &active[0];
    assert_eq!(original.expires_at - start, TimeDelta::hours(24));
    assert_eq!(original.bearer_expires_at - start, TimeDelta::minutes(10));
    let digest_count: (i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM sessions WHERE octet_length(restore_token_hash) = 32),
                (SELECT count(*) FROM session_access_tokens WHERE octet_length(token_hash) = 32)",
    )
    .fetch_one(admin)
    .await
    .unwrap();
    assert_eq!(digest_count, (5, 5));

    let at = original.bearer_expires_at;
    clock.set(at - TimeDelta::microseconds(1));
    let actor = b.authenticate(BearerDigest([*token; 32])).await.unwrap();
    assert_eq!(actor.user_id().as_uuid(), id);
    assert_eq!(actor.session_id(), original.id);
    clock.set(at);
    assert_eq!(
        a.authenticate(BearerDigest([*token; 32])).await.err(),
        Some(AuthError::InvalidBearer)
    );
    assert_eq!(a.logout(actor).await.err(), Some(AuthError::InvalidBearer));
    assert_eq!(
        a.restore(RestoreDigest([*token; 32]), BearerDigest([31; 32]))
            .await
            .err(),
        Some(AuthError::NotRestorable)
    );
    assert_eq!(
        a.authenticate(BearerDigest([*secret; 32])).await.err(),
        Some(AuthError::InvalidBearer)
    );

    let (left, right) = tokio::join!(
        a.restore(RestoreDigest([*secret; 32]), BearerDigest([31; 32])),
        b.restore(RestoreDigest([*secret; 32]), BearerDigest([32; 32])),
    );
    for restored in [left.unwrap(), right.unwrap()] {
        assert_eq!(restored.id, original.id);
        assert_eq!(restored.expires_at, original.expires_at);
        assert_eq!(restored.bearer_expires_at, at + TimeDelta::minutes(10));
    }
    assert_eq!(
        create(&a, id, &hash, 7, 27).await.err(),
        Some(AuthError::SessionLimit)
    );

    for offset in 0..30 {
        a.restore(
            RestoreDigest([*secret; 32]),
            BearerDigest([40 + offset; 32]),
        )
        .await
        .unwrap();
    }
    assert_eq!(
        b.restore(RestoreDigest([*secret; 32]), BearerDigest([70; 32]))
            .await
            .err(),
        Some(AuthError::TokenLimit(600))
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM session_access_tokens WHERE session_id = $1")
            .bind(original.id)
            .fetch_one(admin)
            .await
            .unwrap();
    assert_eq!(count, 32);

    clock.set(at + TimeDelta::minutes(10));
    assert!(
        b.restore(RestoreDigest([*secret; 32]), BearerDigest([70; 32]))
            .await
            .is_ok()
    );
    let count: i64 =
        sqlx::query_scalar("SELECT count(*) FROM session_access_tokens WHERE session_id = $1")
            .bind(original.id)
            .fetch_one(admin)
            .await
            .unwrap();
    assert_eq!(count, 1);
    let other = &active[1];
    let other_bearer = BearerDigest([90; 32]);
    a.restore(RestoreDigest([other.1; 32]), BearerDigest(other_bearer.0))
        .await
        .unwrap();

    let actor = a.authenticate(BearerDigest([70; 32])).await.unwrap();
    let (logout, restore) = tokio::join!(
        a.logout(actor),
        b.restore(RestoreDigest([*secret; 32]), BearerDigest([71; 32])),
    );
    logout.unwrap();
    assert!(matches!(restore, Ok(_) | Err(AuthError::NotRestorable)));
    for token in [31, 32, 70, 71] {
        assert_eq!(
            b.authenticate(BearerDigest([token; 32])).await.err(),
            Some(AuthError::InvalidBearer)
        );
    }
    assert_eq!(
        b.restore(RestoreDigest([*secret; 32]), BearerDigest([72; 32]))
            .await
            .err(),
        Some(AuthError::NotRestorable)
    );
    assert!(b.authenticate(other_bearer).await.is_ok());
    let replacement = create(&b, id, &hash, 7, 27).await.unwrap();
    assert_ne!(replacement.id, original.id);

    clock.set(other.0.expires_at - TimeDelta::microseconds(1));
    let clipped = b
        .restore(RestoreDigest([other.1; 32]), BearerDigest([92; 32]))
        .await
        .unwrap();
    assert_eq!(clipped.bearer_expires_at, other.0.expires_at);
    assert!(a.authenticate(BearerDigest([92; 32])).await.is_ok());
    clock.set(other.0.expires_at);
    assert_eq!(
        a.authenticate(BearerDigest([92; 32])).await.err(),
        Some(AuthError::InvalidBearer)
    );
    assert_eq!(
        b.restore(RestoreDigest([other.1; 32]), BearerDigest([93; 32]))
            .await
            .err(),
        Some(AuthError::NotRestorable)
    );
    assert!(create(&a, id, &hash, 8, 28).await.is_ok());

    // Der Cleanup darf Sperren überspringen und niemals mehr als 100 Eltern pro Lauf löschen.
    let expired = Utc::now() - TimeDelta::hours(48);
    let protected_id: Uuid = sqlx::query_scalar(
        "INSERT INTO sessions (id, user_id, restore_token_hash, created_at, expires_at)
         VALUES (gen_random_uuid(), $1, decode(repeat('fe', 32), 'hex'), $2, $3) RETURNING id",
    )
    .bind(id)
    .bind(expired)
    .bind(session_end(expired))
    .fetch_one(admin)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO sessions (id, user_id, restore_token_hash, created_at, expires_at)
         SELECT gen_random_uuid(), $1, sha256(int4send(n)), $2, $3 FROM generate_series(1, 101) n",
    )
    .bind(id)
    .bind(expired)
    .bind(session_end(expired))
    .execute(admin)
    .await
    .unwrap();
    let mut lock = pool_a.begin().await.unwrap();
    sqlx::query("SELECT id FROM sessions WHERE id = $1 FOR NO KEY UPDATE")
        .bind(protected_id)
        .execute(&mut *lock)
        .await
        .unwrap();
    assert_eq!(clean_expired_sessions(&pool_b).await.unwrap().0, 100);
    assert!(
        sqlx::query_scalar::<_, bool>("SELECT EXISTS (SELECT FROM sessions WHERE id = $1)")
            .bind(protected_id)
            .fetch_one(admin)
            .await
            .unwrap()
    );
    lock.rollback().await.unwrap();
    assert!(clean_expired_sessions(&pool_b).await.unwrap().0 >= 2);

    let (token, digest) = OpaqueTokens.generate().unwrap();
    assert_eq!(OpaqueTokens.digest(&token), Some(digest));
}
