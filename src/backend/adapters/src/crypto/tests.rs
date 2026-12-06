use std::time::Instant;

use argon2::{PasswordVerifier, password_hash::PasswordHash as Phc};
use zeroize::Zeroizing;

use super::*;

fn password() -> Password {
    Password::validate(Zeroizing::new("  synthetisch 🐈 e\u{301} ".into()))
        .ok()
        .unwrap()
}

#[tokio::test]
async fn hashes_exact_password_with_argon2id_parameters_and_independent_random_salts() {
    let hasher = Argon2id::new();
    let (left, right) = tokio::join!(hasher.hash(password()), hasher.hash(password()));
    let left = left.unwrap();
    let right = right.unwrap();
    let first = Phc::new(left.as_str()).unwrap();
    let second = Phc::new(right.as_str()).unwrap();
    assert_ne!(first.salt, second.salt);
    for hash in [first, second] {
        assert_eq!(hash.algorithm.as_str(), "argon2id");
        assert_eq!(hash.version, Some(19));
        assert_eq!(hash.params.get_decimal("m"), Some(19_456));
        assert_eq!(hash.params.get_decimal("t"), Some(2));
        assert_eq!(hash.params.get_decimal("p"), Some(1));
        let mut salt = [0; 32];
        assert_eq!(hash.salt.unwrap().decode_b64(&mut salt).unwrap().len(), 16);
        let passwd = password();
        assert!(
            Argon2::default()
                .verify_password(passwd.as_bytes(), &hash)
                .is_ok()
        );
        let trimmed = str::from_utf8(passwd.as_bytes()).unwrap().trim();
        assert!(
            Argon2::default()
                .verify_password(trimmed.as_bytes(), &hash)
                .is_err()
        );
    }
}

#[tokio::test]
async fn rejects_new_hashes_when_both_slots_are_occupied() {
    let hasher = Argon2id::new();
    let permits = hasher
        .jobs
        .acquire_many(MAX_HASH_JOBS as u32)
        .await
        .unwrap();
    assert_eq!(hasher.hash(password()).await.err(), Some(HashError::Busy));
    drop(permits);
    assert!(hasher.hash(password()).await.is_ok());
}

#[tokio::test]
#[ignore = "expliziter Release-Benchmark auf der verfügbaren Hardware"]
async fn argon2id_release_benchmark() {
    let hasher = Argon2id::new();
    hasher.hash(password()).await.unwrap();
    let mut serial = Vec::new();
    let mut parallel = Vec::new();
    for _ in 0..20 {
        let time = Instant::now();
        hasher.hash(password()).await.unwrap();
        serial.push(time.elapsed().as_secs_f64() * 1_000.0);
    }
    for _ in 0..10 {
        let time = Instant::now();
        let (left, right) = tokio::join!(hasher.hash(password()), hasher.hash(password()));
        left.unwrap();
        right.unwrap();
        parallel.push(time.elapsed().as_secs_f64() * 1_000.0);
    }
    for (label, values) in [("single", &mut serial), ("pair", &mut parallel)] {
        values.sort_by(f64::total_cmp);
        let median = (values[values.len() / 2 - 1] + values[values.len() / 2]) / 2.0;
        println!(
            "{label} n={} min={:.2}ms median={median:.2}ms p95={:.2}ms max={:.2}ms",
            values.len(),
            values[0],
            values[(values.len() * 95).div_ceil(100) - 1],
            values[values.len() - 1]
        );
    }
}

#[tokio::test]
async fn verifies_existing_s12_hashes_and_rejects_bad_credentials_with_bounded_phc() {
    assert!(accepted_phc(DUMMY_PHC).is_some());
    let verifier = Argon2id::new();
    let stored = verifier.hash(password()).await.unwrap();
    assert!(matches!(
        verifier.verify(password(), Some(&stored)).await.unwrap(),
        PasswordVerification::Valid
    ));
    let wrong = Password::validate(Zeroizing::new("synthetisch und falsch".into())).unwrap();
    assert!(matches!(
        verifier.verify(wrong, Some(&stored)).await.unwrap(),
        PasswordVerification::Invalid
    ));
    assert!(matches!(
        verifier.verify(password(), None).await.unwrap(),
        PasswordVerification::Invalid
    ));
    for (from, to) in [
        ("v=19", "v=16"),
        ("argon2id", "argon2i"),
        ("m=19456", "m=4294967295"),
        ("m=19456", "m=8"),
        ("t=2", "t=99999"),
        ("p=1", "p=32"),
        ("p=1", "p=1,keyid=AA"),
        ("p=1", "keyid=AA"),
        ("m=19456", "data=AA"),
        ("t=2", "keyid=AA"),
    ] {
        let invalid = stored.as_str().replace(from, to);
        assert!(accepted_phc(&invalid).is_none());
        let hash = PasswordHash::from_encoded(invalid);
        assert!(matches!(
            verifier.verify(password(), Some(&hash)).await.unwrap(),
            PasswordVerification::Invalid
        ));
    }
    let large = PasswordHash::from_encoded("a".repeat(4096));
    assert!(matches!(
        verifier.verify(password(), Some(&large)).await.unwrap(),
        PasswordVerification::Invalid
    ));
}

#[tokio::test]
async fn rehashes_a_valid_noncanonical_parameter_order_with_a_fresh_salt() {
    let verifier = Argon2id::new();
    let stored = verifier.hash(password()).await.unwrap();
    let reordered =
        PasswordHash::from_encoded(stored.as_str().replace(PHC_PARAMS, "p=1,t=2,m=19456"));
    let PasswordVerification::Rehashed(replacement) =
        verifier.verify(password(), Some(&reordered)).await.unwrap()
    else {
        panic!("verifizierter Hash mit nicht kanonischer Parameterreihenfolge");
    };
    assert_ne!(stored.as_str(), replacement.as_str());
    assert!(matches!(
        verifier
            .verify(password(), Some(&replacement))
            .await
            .unwrap(),
        PasswordVerification::Valid
    ));
}

#[tokio::test]
async fn hash_and_verify_share_slots_and_cancellation_does_not_release_a_running_slot() {
    let hasher = Argon2id::new();
    let (release, blocker) = std::sync::mpsc::channel::<()>();
    let (entered, started) = tokio::sync::oneshot::channel();
    let other = hasher.clone();
    let pending = tokio::spawn(async move {
        other
            .blocking(move || {
                entered.send(()).unwrap();
                blocker.recv().unwrap();
                Ok(())
            })
            .await
    });
    started.await.unwrap();
    let permit = hasher.jobs.try_acquire().unwrap();
    pending.abort();
    assert!(pending.await.unwrap_err().is_cancelled());
    assert_eq!(
        hasher.verify(password(), None).await.err(),
        Some(HashError::Busy)
    );
    assert_eq!(hasher.hash(password()).await.err(), Some(HashError::Busy));
    release.send(()).unwrap();
    drop(permit);
    assert!(matches!(
        hasher.verify(password(), None).await.unwrap(),
        PasswordVerification::Invalid
    ));
}

#[test]
fn opaque_tokens_are_independent_and_only_canonical_base64url_is_accepted() {
    use stadtconnect_core::ports::sessions::SessionTokens;
    let (first, digest) = OpaqueTokens.generate().unwrap();
    let (second, other_digest) = OpaqueTokens.generate().unwrap();
    assert_eq!(first.len(), 43);
    assert_ne!(*first, *second);
    assert_ne!(digest, other_digest);
    assert_eq!(OpaqueTokens.digest(&first), Some(digest));
    for malformed in [
        String::new(),
        format!("{}=", *first),
        format!("{}B", "A".repeat(42)),
        "/".repeat(43),
    ] {
        assert!(OpaqueTokens.digest(&malformed).is_none());
    }
}
