use chrono::{DateTime, Utc};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticipationStatus {
    Host(DateTime<Utc>),
    Confirmed(DateTime<Utc>),
    None,
}

pub struct OwnParticipation {
    pub meetup_id: Uuid,
    pub status: ParticipationStatus,
}

impl ParticipationStatus {
    pub fn from_membership(is_host: bool, joined_at: Option<DateTime<Utc>>) -> Self {
        match joined_at {
            Some(time) if is_host => Self::Host(time),
            Some(time) => Self::Confirmed(time),
            None => Self::None,
        }
    }
}

#[derive(Clone, Copy)]
pub enum ParticipationChange {
    Join,
    Withdraw,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParticipationConflict {
    Started,
    HostWithdrawal,
    AlreadyJoined,
    Full,
}

pub struct ParticipationSnapshot {
    pub starts_at: DateTime<Utc>,
    pub status: ParticipationStatus,
    pub capacity: i16,
    pub participant_count: i64,
}

impl ParticipationSnapshot {
    pub fn check(
        &self,
        change: ParticipationChange,
        now: DateTime<Utc>,
    ) -> Result<(), ParticipationConflict> {
        use ParticipationConflict::*;
        if self.starts_at <= now {
            return Err(Started);
        }
        match change {
            ParticipationChange::Join if self.status != ParticipationStatus::None => {
                Err(AlreadyJoined)
            }
            ParticipationChange::Join if self.participant_count >= i64::from(self.capacity) => {
                Err(Full)
            }
            ParticipationChange::Withdraw
                if matches!(self.status, ParticipationStatus::Host(_)) =>
            {
                Err(HostWithdrawal)
            }
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests;
