use std::net::IpAddr;

use uuid::Uuid;

use crate::{
    domain::accounts::{
        BirthDate, DisplayName, NewAccount, Password, RegisteredAccount, UniversityDomains,
        UniversityEmail, UserId,
    },
    ports::{
        accounts::{
            AccountRepository, AccountWriteError, HashError, PasswordHasher, RateLimitError,
            RateLimiter, RegisterAccount, RegistrationError, RegistrationInput,
        },
        time::Clock,
    },
};

pub struct RegisterUniversityAccount<R, H, L, C> {
    repository: R,
    hasher: H,
    limiter: L,
    clock: C,
    domains: UniversityDomains,
}

impl<R, H, L, C> RegisterUniversityAccount<R, H, L, C> {
    pub fn new(repository: R, hasher: H, limiter: L, clock: C, domains: UniversityDomains) -> Self {
        Self {
            repository,
            hasher,
            limiter,
            clock,
            domains,
        }
    }
}

impl<R: AccountRepository, H: PasswordHasher, L: RateLimiter, C: Clock> RegisterAccount
    for RegisterUniversityAccount<R, H, L, C>
{
    async fn admit_client(&self, client: IpAddr) -> Result<(), RegistrationError> {
        self.limiter
            .reserve_client(client)
            .await
            .map_err(limit_error)
    }

    async fn register(
        &self,
        input: RegistrationInput,
    ) -> Result<RegisteredAccount, RegistrationError> {
        let now = self.clock.now();
        let email = UniversityEmail::parse(&input.email, &self.domains)
            .map_err(RegistrationError::Invalid)?;
        self.limiter
            .reserve_email(&email)
            .await
            .map_err(limit_error)?;
        let display_name =
            DisplayName::parse(&input.display_name).map_err(RegistrationError::Invalid)?;
        let birth_date =
            BirthDate::parse(&input.birth_date, now).map_err(RegistrationError::Invalid)?;
        let password = Password::validate(input.password).map_err(RegistrationError::Invalid)?;
        let password_hash = self
            .hasher
            .hash(password)
            .await
            .map_err(|error| match error {
                HashError::Busy => RegistrationError::Unavailable,
                HashError::Failed => RegistrationError::Internal,
            })?;
        let new_account = NewAccount {
            account: RegisteredAccount {
                id: UserId::from_uuid(Uuid::new_v4()),
                display_name,
                created_at: now,
            },
            email,
            birth_date,
            password_hash,
        };

        self.repository
            .insert(&new_account)
            .await
            .map_err(|error| match error {
                AccountWriteError::Conflict => RegistrationError::Conflict,
                AccountWriteError::Unavailable => RegistrationError::Unavailable,
                AccountWriteError::Failed => RegistrationError::Internal,
            })?;
        Ok(new_account.account)
    }
}

fn limit_error(error: RateLimitError) -> RegistrationError {
    match error {
        RateLimitError::Limited { retry_after } => RegistrationError::RateLimited { retry_after },
        RateLimitError::Unavailable => RegistrationError::Unavailable,
    }
}

#[cfg(test)]
mod tests;
