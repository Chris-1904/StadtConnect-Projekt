use std::sync::Arc;

use argon2::{Algorithm, Argon2, Params, PasswordHasher as _, Version, password_hash::SaltString};
use rand_core::{OsRng, RngCore};
use stadtconnect_core::{
    domain::accounts::{Password, PasswordHash},
    ports::accounts::{HashError, PasswordHasher},
};
use tokio::sync::Semaphore;

const MEMORY_KIB: u32 = 19 * 1024;
const ITERATIONS: u32 = 2;
const PARALLELISM: u32 = 1;
const MAX_HASH_JOBS: usize = 2;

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

impl PasswordHasher for Argon2id {
    async fn hash(&self, password: Password) -> Result<PasswordHash, HashError> {
        let permit = Arc::clone(&self.jobs)
            .try_acquire_owned()
            .map_err(|_| HashError::Busy)?;
        tokio::task::spawn_blocking(move || {
            // Der Slot bleibt auch beim Abbruch des HTTP-Futures bis zum Jobende gebunden.
            let _permit = permit;
            hash_password(password)
        })
        .await
        .map_err(|_| HashError::Failed)?
    }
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
