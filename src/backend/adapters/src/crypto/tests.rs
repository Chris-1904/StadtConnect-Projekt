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
