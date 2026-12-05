use chrono::{DateTime, TimeDelta, Utc};
use uuid::Uuid;
use zeroize::Zeroizing;

use super::accounts::{DisplayName, UserId};

pub const MAX_SESSIONS: i64 = 5;
pub const MAX_ACCESS_TOKENS: i64 = 32;

pub fn session_end(now: DateTime<Utc>) -> DateTime<Utc> {
    now + TimeDelta::hours(24)
}

pub fn bearer_end(now: DateTime<Utc>, session_end: DateTime<Utc>) -> DateTime<Utc> {
    (now + TimeDelta::minutes(10)).min(session_end)
}

pub fn retry_seconds(now: DateTime<Utc>, expires_at: DateTime<Utc>) -> u64 {
    let duration = expires_at - now;
    (duration.num_seconds() + i64::from(duration.subsec_nanos() > 0)).max(1) as u64
}

pub struct RestoreDigest(pub [u8; 32]);
pub struct BearerDigest(pub [u8; 32]);

pub struct SessionAccount {
    pub id: UserId,
    pub display_name: DisplayName,
}

pub struct Session {
    pub id: Uuid,
    pub account: SessionAccount,
    pub expires_at: DateTime<Utc>,
    pub bearer_expires_at: DateTime<Utc>,
}

pub struct SessionGrant {
    pub session: Session,
    pub bearer: Zeroizing<String>,
}

pub struct LoginGrant {
    pub access: SessionGrant,
    pub restore: Zeroizing<String>,
}

pub struct Authenticated {
    user_id: UserId,
    session_id: Uuid,
    bearer: BearerDigest,
}

impl Authenticated {
    pub fn new(user_id: UserId, session_id: Uuid, bearer: BearerDigest) -> Self {
        Self {
            user_id,
            session_id,
            bearer,
        }
    }

    pub fn user_id(&self) -> UserId {
        self.user_id
    }

    pub fn session_id(&self) -> Uuid {
        self.session_id
    }

    pub fn bearer(&self) -> &BearerDigest {
        &self.bearer
    }
}
