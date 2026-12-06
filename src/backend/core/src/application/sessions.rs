use std::net::IpAddr;

use crate::{
    domain::{
        accounts::{Password, UniversityDomains, UniversityEmail},
        sessions::{Authenticated, BearerDigest, LoginGrant, RestoreDigest, SessionGrant},
    },
    ports::{
        accounts::HashError,
        sessions::{
            AuthError, AuthRateLimiter, AuthenticateBearer, CredentialRepository, LoginInput,
            ManageSessions, PasswordVerification, SessionRepository, SessionTokens, VerifyPassword,
        },
    },
};

pub struct AccountSessions<A, S, H, T, L> {
    accounts: A,
    sessions: S,
    verifier: H,
    tokens: T,
    limits: L,
    domains: UniversityDomains,
}

impl<A, S, H, T, L> AccountSessions<A, S, H, T, L> {
    pub fn new(
        accounts: A,
        sessions: S,
        verifier: H,
        tokens: T,
        limits: L,
        domains: UniversityDomains,
    ) -> Self {
        Self {
            accounts,
            sessions,
            verifier,
            tokens,
            limits,
            domains,
        }
    }
}

impl<A: Send + Sync, S: SessionRepository, H: Send + Sync, T: SessionTokens, L: Send + Sync>
    AuthenticateBearer for AccountSessions<A, S, H, T, L>
{
    async fn authenticate(&self, bearer: &str) -> Result<Authenticated, AuthError> {
        let digest = self.tokens.digest(bearer).ok_or(AuthError::InvalidBearer)?;
        self.sessions.authenticate(BearerDigest(digest)).await
    }
}

impl<
    A: CredentialRepository,
    S: SessionRepository,
    H: VerifyPassword,
    T: SessionTokens,
    L: AuthRateLimiter,
> ManageSessions for AccountSessions<A, S, H, T, L>
{
    async fn admit_login(&self, source: IpAddr) -> Result<(), AuthError> {
        self.limits.admit_login(source).await
    }

    async fn admit_restore(&self, source: IpAddr) -> Result<(), AuthError> {
        self.limits.admit_restore(source).await
    }

    async fn login(&self, input: LoginInput) -> Result<LoginGrant, AuthError> {
        let email =
            UniversityEmail::parse(&input.email, &self.domains).map_err(AuthError::Invalid)?;
        self.limits.admit_email(&email).await?;
        let password = Password::validate(input.password).map_err(AuthError::Invalid)?;
        let credentials = self.accounts.credentials(&email).await?;
        let verification = self
            .verifier
            .verify(password, credentials.as_ref().map(|account| &account.hash))
            .await
            .map_err(|error| match error {
                HashError::Busy => AuthError::Unavailable,
                HashError::Failed => AuthError::Internal,
            })?;
        let replacement = match verification {
            PasswordVerification::Invalid => return Err(AuthError::Credentials),
            PasswordVerification::Valid => None,
            PasswordVerification::Rehashed(hash) => Some(hash),
        };
        let credentials = credentials.ok_or(AuthError::Credentials)?;
        let (restore, restore_digest) = self.tokens.generate()?;
        let (bearer, bearer_digest) = self.tokens.generate()?;
        let session = self
            .sessions
            .create(
                credentials,
                replacement,
                RestoreDigest(restore_digest),
                BearerDigest(bearer_digest),
            )
            .await?;
        Ok(LoginGrant {
            access: SessionGrant { session, bearer },
            restore,
        })
    }

    async fn restore(&self, secret: &str) -> Result<SessionGrant, AuthError> {
        let digest = self.tokens.digest(secret).ok_or(AuthError::NotRestorable)?;
        let (bearer, bearer_digest) = self.tokens.generate()?;
        let session = self
            .sessions
            .restore(RestoreDigest(digest), BearerDigest(bearer_digest))
            .await?;
        Ok(SessionGrant { session, bearer })
    }

    async fn logout(&self, actor: Authenticated) -> Result<(), AuthError> {
        self.sessions.logout(actor).await
    }
}

#[cfg(test)]
mod tests;
