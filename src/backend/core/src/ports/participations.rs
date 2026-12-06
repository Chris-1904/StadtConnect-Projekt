use std::future::Future;

use uuid::Uuid;

use crate::domain::{
    participations::{OwnParticipation, ParticipationChange, ParticipationConflict},
    sessions::Authenticated,
};

#[derive(Debug, PartialEq, Eq)]
pub enum ParticipationError {
    NotFound,
    InvalidBearer,
    Conflict(ParticipationConflict),
    Unavailable,
    Internal,
}

pub trait ManageParticipation: Send + Sync {
    fn get_own(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> impl Future<Output = Result<OwnParticipation, ParticipationError>> + Send;

    fn join(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> impl Future<Output = Result<OwnParticipation, ParticipationError>> + Send;

    fn withdraw(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> impl Future<Output = Result<(), ParticipationError>> + Send;
}

pub trait ParticipationRepository: Send + Sync {
    fn find_own(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> impl Future<Output = Result<OwnParticipation, ParticipationError>> + Send;

    /// Sperrt Sitzung und Treffen, prüft die Core-Regeln am aktuellen Snapshot
    /// und speichert die Änderung innerhalb derselben Transaktion.
    fn change_own(
        &self,
        actor: Authenticated,
        id: Uuid,
        change: ParticipationChange,
    ) -> impl Future<Output = Result<OwnParticipation, ParticipationError>> + Send;
}
