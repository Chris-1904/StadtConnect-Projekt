use std::{future::Future, net::IpAddr};

use zeroize::Zeroizing;

use crate::domain::{
    accounts::{FieldError, Password, PasswordHash, UniversityEmail, UserId},
    sessions::{Authenticated, BearerDigest, LoginGrant, RestoreDigest, Session, SessionGrant},
};

#[derive(Debug, PartialEq, Eq)]
pub enum AuthError {
    Invalid(FieldError),
    Credentials,
    InvalidBearer,
    NotRestorable,
    SessionLimit,
    TokenLimit(u64),
    RateLimited(u64),
    Unavailable,
    Internal,
}

pub struct LoginInput {
    pub email: String,
    pub password: Zeroizing<String>,
}

pub trait AuthenticateBearer: Send + Sync {
    fn authenticate(
        &self,
        bearer: &str,
    ) -> impl Future<Output = Result<Authenticated, AuthError>> + Send;
}

pub trait ManageSessions: AuthenticateBearer {
    fn admit_login(&self, source: IpAddr) -> impl Future<Output = Result<(), AuthError>> + Send;
    fn admit_restore(&self, source: IpAddr) -> impl Future<Output = Result<(), AuthError>> + Send;
    fn login(
        &self,
        input: LoginInput,
    ) -> impl Future<Output = Result<LoginGrant, AuthError>> + Send;
    fn restore(&self, secret: &str)
    -> impl Future<Output = Result<SessionGrant, AuthError>> + Send;
    fn logout(&self, actor: Authenticated) -> impl Future<Output = Result<(), AuthError>> + Send;
}

pub struct Credentials {
    pub user_id: UserId,
    pub hash: PasswordHash,
}

pub trait CredentialRepository: Send + Sync {
    fn credentials(
        &self,
        email: &UniversityEmail,
    ) -> impl Future<Output = Result<Option<Credentials>, AuthError>> + Send;
}

pub enum PasswordVerification {
    Invalid,
    Valid,
    Rehashed(PasswordHash),
}

pub trait VerifyPassword: Send + Sync {
    /// Ohne zulässigen gespeicherten Hash wird der Dummy-Pfad ausgeführt.
    fn verify(
        &self,
        password: Password,
        stored: Option<&PasswordHash>,
    ) -> impl Future<Output = Result<PasswordVerification, super::accounts::HashError>> + Send;
}

pub trait SessionTokens: Send + Sync {
    fn generate(&self) -> Result<(Zeroizing<String>, [u8; 32]), AuthError>;
    fn digest(&self, secret: &str) -> Option<[u8; 32]>;
}

pub trait AuthRateLimiter: Send + Sync {
    fn admit_login(&self, source: IpAddr) -> impl Future<Output = Result<(), AuthError>> + Send;
    fn admit_restore(&self, source: IpAddr) -> impl Future<Output = Result<(), AuthError>> + Send;
    fn admit_email(
        &self,
        email: &UniversityEmail,
    ) -> impl Future<Output = Result<(), AuthError>> + Send;
}

pub trait SessionRepository: Send + Sync {
    fn create(
        &self,
        credentials: Credentials,
        replacement: Option<PasswordHash>,
        restore: RestoreDigest,
        bearer: BearerDigest,
    ) -> impl Future<Output = Result<Session, AuthError>> + Send;

    fn restore(
        &self,
        restore: RestoreDigest,
        bearer: BearerDigest,
    ) -> impl Future<Output = Result<Session, AuthError>> + Send;

    fn authenticate(
        &self,
        bearer: BearerDigest,
    ) -> impl Future<Output = Result<Authenticated, AuthError>> + Send;

    fn logout(&self, actor: Authenticated) -> impl Future<Output = Result<(), AuthError>> + Send;
}
