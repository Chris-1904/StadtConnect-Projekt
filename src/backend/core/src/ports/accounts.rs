use std::{future::Future, net::IpAddr};

use zeroize::Zeroizing;

use crate::domain::accounts::{
    FieldError, NewAccount, Password, PasswordHash, RegisteredAccount, UniversityEmail,
};

pub struct RegistrationInput {
    pub display_name: String,
    pub email: String,
    pub birth_date: String,
    pub password: Zeroizing<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum RegistrationError {
    Invalid(FieldError),
    Conflict,
    RateLimited { retry_after: u64 },
    Unavailable,
    Internal,
}

pub trait RegisterAccount: Send + Sync {
    fn admit_client(
        &self,
        client: IpAddr,
    ) -> impl Future<Output = Result<(), RegistrationError>> + Send;

    /// Der Aufrufer reserviert vor dem Lesen des Bodys ein Clientbudget.
    fn register(
        &self,
        input: RegistrationInput,
    ) -> impl Future<Output = Result<RegisteredAccount, RegistrationError>> + Send;
}

pub trait AccountRepository: Send + Sync {
    fn insert(
        &self,
        account: &NewAccount,
    ) -> impl Future<Output = Result<(), AccountWriteError>> + Send;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountWriteError {
    Conflict,
    Unavailable,
    Failed,
}

pub trait PasswordHasher: Send + Sync {
    fn hash(
        &self,
        password: Password,
    ) -> impl Future<Output = Result<PasswordHash, HashError>> + Send;
}

#[derive(Debug, PartialEq, Eq)]
pub enum HashError {
    Busy,
    Failed,
}

pub trait RateLimiter: Send + Sync {
    fn reserve_client(
        &self,
        client: IpAddr,
    ) -> impl Future<Output = Result<(), RateLimitError>> + Send;

    fn reserve_email(
        &self,
        email: &UniversityEmail,
    ) -> impl Future<Output = Result<(), RateLimitError>> + Send;
}

#[derive(Debug, PartialEq, Eq)]
pub enum RateLimitError {
    Limited { retry_after: u64 },
    Unavailable,
}
