use uuid::Uuid;

use crate::{
    domain::{
        participations::{OwnParticipation, ParticipationChange},
        sessions::Authenticated,
    },
    ports::participations::{ManageParticipation, ParticipationError, ParticipationRepository},
};

pub struct Participations<R> {
    repository: R,
}

impl<R: ParticipationRepository> Participations<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }
}

impl<R: ParticipationRepository> ManageParticipation for Participations<R> {
    async fn get_own(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> Result<OwnParticipation, ParticipationError> {
        self.repository.find_own(actor, id).await
    }

    async fn join(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> Result<OwnParticipation, ParticipationError> {
        self.repository
            .change_own(actor, id, ParticipationChange::Join)
            .await
    }

    async fn withdraw(&self, actor: Authenticated, id: Uuid) -> Result<(), ParticipationError> {
        self.repository
            .change_own(actor, id, ParticipationChange::Withdraw)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
