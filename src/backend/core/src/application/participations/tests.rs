use crate::domain::{
    accounts::UserId,
    participations::{ParticipationConflict, ParticipationStatus},
    sessions::BearerDigest,
};

use super::*;

struct Repository(Uuid);

impl Repository {
    fn check(&self, actor: Authenticated, id: Uuid) {
        assert_eq!(id, self.0);
        assert_eq!(actor.user_id().as_uuid(), Uuid::from_u128(1));
        assert_eq!(actor.session_id(), Uuid::from_u128(2));
        assert_eq!(actor.bearer().0, [3; 32]);
    }
}

impl ParticipationRepository for Repository {
    async fn find_own(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> Result<OwnParticipation, ParticipationError> {
        self.check(actor, id);
        Ok(OwnParticipation {
            meetup_id: id,
            status: ParticipationStatus::None,
        })
    }

    async fn change_own(
        &self,
        actor: Authenticated,
        id: Uuid,
        change: ParticipationChange,
    ) -> Result<OwnParticipation, ParticipationError> {
        self.check(actor, id);
        match change {
            ParticipationChange::Join => {
                Err(ParticipationError::Conflict(ParticipationConflict::Full))
            }
            ParticipationChange::Withdraw => Ok(OwnParticipation {
                meetup_id: id,
                status: ParticipationStatus::None,
            }),
        }
    }
}

#[tokio::test]
async fn commands_use_the_authenticated_actor_and_propagate_results() {
    let actor = || {
        Authenticated::new(
            UserId::from_uuid(Uuid::from_u128(1)),
            Uuid::from_u128(2),
            BearerDigest([3; 32]),
        )
    };
    let id = Uuid::from_u128(4);
    let participation = Participations::new(Repository(id));
    assert_eq!(
        participation.get_own(actor(), id).await.unwrap().status,
        ParticipationStatus::None
    );
    assert!(matches!(
        participation.join(actor(), id).await,
        Err(ParticipationError::Conflict(ParticipationConflict::Full))
    ));
    participation.withdraw(actor(), id).await.unwrap();
}
