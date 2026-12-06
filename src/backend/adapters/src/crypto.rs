use std::sync::Arc;

use argon2::{
    Algorithm, Argon2, Params, PasswordHash as Phc, PasswordHasher as _, PasswordVerifier as _,
    Version, password_hash::SaltString,
};
use rand_core::{OsRng, RngCore};
use stadtconnect_core::{
    domain::accounts::{Password, PasswordHash},
    ports::{
        accounts::{HashError, PasswordHasher},
        sessions::{PasswordVerification, VerifyPassword},
    },
};
use tokio::sync::Semaphore;

const MEMORY_KIB: u32 = 19 * 1024;
const ITERATIONS: u32 = 2;
const PARALLELISM: u32 = 1;
const MAX_HASH_JOBS: usize = 2;

mod tokens;
pub use tokens::OpaqueTokens;

// Öffentlicher Dummy mit dem identischen Kostenprofil der S1.2-Hashes.
const PHC_PARAMS: &str = "m=19456,t=2,p=1";
const DUMMY_PHC: &str = "$argon2id$v=19$m=19456,t=2,p=1$AAAAAAAAAAAAAAAAAAAAAA$AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

#[derive(Clone)]
pub struct Argon2id {
    jobs: Arc<Semaphore>,
}

impl Argon2id {
    pub fn new() -> Self {
        Self {
            jobs: Arc::new(Semaphore::new(MAX_HASH_JOBS)),
        }
    }
}

impl Default for Argon2id {
    fn default() -> Self {
        Self::new()
    }
}

impl Argon2id {
    async fn blocking<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> Result<T, HashError> + Send + 'static,
    ) -> Result<T, HashError> {
        let permit = Arc::clone(&self.jobs)
            .try_acquire_owned()
            .map_err(|_| HashError::Busy)?;
        tokio::task::spawn_blocking(move || {
            // Der Slot bleibt auch beim Abbruch des HTTP-Futures bis zum Jobende gebunden.
            let _permit = permit;
            job()
        })
        .await
        .map_err(|_| HashError::Failed)?
    }
}

impl PasswordHasher for Argon2id {
    async fn hash(&self, password: Password) -> Result<PasswordHash, HashError> {
        self.blocking(move || hash_password(password)).await
    }
}

impl VerifyPassword for Argon2id {
    async fn verify(
        &self,
        password: Password,
        stored: Option<&PasswordHash>,
    ) -> Result<PasswordVerification, HashError> {
        let stored = stored
            .map(PasswordHash::as_str)
            .filter(|hash| hash.len() <= 128)
            .map(|hash| zeroize::Zeroizing::new(hash.to_owned()));
        self.blocking(move || {
            let accepted = stored.as_ref().and_then(|hash| accepted_phc(hash.as_str()));
            let phc = accepted
                .clone()
                .unwrap_or_else(|| Phc::new(DUMMY_PHC).expect("fester Dummy-PHC"));
            let verified = Argon2::default()
                .verify_password(password.as_bytes(), &phc)
                .is_ok();
            if !verified || accepted.is_none() {
                return Ok(PasswordVerification::Invalid);
            }
            if phc.params.as_str() != PHC_PARAMS {
                return hash_password(password).map(PasswordVerification::Rehashed);
            }
            Ok(PasswordVerification::Valid)
        })
        .await
    }
}

fn accepted_phc(encoded: &str) -> Option<Phc<'_>> {
    let phc = Phc::new(encoded).ok()?;
    let mut salt = [0; 64];
    (phc.algorithm.as_str() == "argon2id"
        && phc.version == Some(19)
        && phc.params.iter().count() == 3
        && phc.params.get_decimal("m") == Some(MEMORY_KIB)
        && phc.params.get_decimal("t") == Some(ITERATIONS)
        && phc.params.get_decimal("p") == Some(PARALLELISM)
        && phc.salt?.decode_b64(&mut salt).ok()?.len() == 16
        && phc.hash?.len() == 32)
        .then_some(phc)
}

fn hash_password(password: Password) -> Result<PasswordHash, HashError> {
    let params =
        Params::new(MEMORY_KIB, ITERATIONS, PARALLELISM, None).map_err(|_| HashError::Failed)?;
    let mut salt = [0; 16];
    OsRng
        .try_fill_bytes(&mut salt)
        .map_err(|_| HashError::Failed)?;
    let salt = SaltString::encode_b64(&salt).map_err(|_| HashError::Failed)?;
    let phc = Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password(password.as_bytes(), &salt)
        .map_err(|_| HashError::Failed)?;
    Ok(PasswordHash::from_encoded(phc.to_string()))
}

#[cfg(test)]
mod tests;
