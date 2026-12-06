use chrono::{DateTime, Utc};
use sqlx::PgPool;
use stadtconnect_core::{
    domain::{
        participations::{
            OwnParticipation, ParticipationChange, ParticipationSnapshot, ParticipationStatus,
        },
        sessions::Authenticated,
    },
    ports::{
        participations::{ParticipationError, ParticipationRepository},
        sessions::AuthError,
    },
};
use uuid::Uuid;

use super::DATABASE_TIMEOUT;
use crate::postgres::{PostgresSessions, sessions::database_error};

pub struct PostgresParticipations {
    pool: PgPool,
    sessions: PostgresSessions,
}

impl PostgresParticipations {
    pub fn new(pool: PgPool, sessions: PostgresSessions) -> Self {
        Self { pool, sessions }
    }
}

impl ParticipationRepository for PostgresParticipations {
    async fn find_own(
        &self,
        actor: Authenticated,
        id: Uuid,
    ) -> Result<OwnParticipation, ParticipationError> {
        let select = sqlx::query_as::<_, (bool, Option<DateTime<Utc>>)>(
            "SELECT m.host_id = $2, p.joined_at FROM meetups m
             LEFT JOIN participations p ON p.meetup_id = m.id AND p.user_id = $2
             WHERE m.id = $1",
        )
        .bind(id)
        .bind(actor.user_id().as_uuid());
        let (is_host, joined_at) =
            tokio::time::timeout(DATABASE_TIMEOUT, select.fetch_optional(&self.pool))
                .await
                .map_err(|_| ParticipationError::Unavailable)?
                .map_err(storage_error)?
                .ok_or(ParticipationError::NotFound)?;
        Ok(OwnParticipation {
            meetup_id: id,
            status: ParticipationStatus::from_membership(is_host, joined_at),
        })
    }

    async fn change_own(
        &self,
        actor: Authenticated,
        id: Uuid,
        change: ParticipationChange,
    ) -> Result<OwnParticipation, ParticipationError> {
        tokio::time::timeout(DATABASE_TIMEOUT, self.change(&actor, id, change))
            .await
            .map_err(|_| ParticipationError::Unavailable)?
    }
}

impl PostgresParticipations {
    async fn change(
        &self,
        actor: &Authenticated,
        id: Uuid,
        change: ParticipationChange,
    ) -> Result<OwnParticipation, ParticipationError> {
        let mut tx = self.pool.begin().await.map_err(storage_error)?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL READ COMMITTED")
            .execute(&mut *tx)
            .await
            .map_err(storage_error)?;
        self.sessions
            .lock_and_revalidate(&mut tx, actor)
            .await
            .map_err(auth_error)?;

        let locked: Option<Uuid> =
            sqlx::query_scalar("SELECT id FROM meetups WHERE id = $1 FOR UPDATE")
                .bind(id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(storage_error)?;

        let id = locked.ok_or(ParticipationError::NotFound)?;
        let user = actor.user_id().as_uuid();
        // Ein neuer READ-COMMITTED-Snapshot sieht auch Teilnahmen des vorherigen Schreibers.
        let (starts_at, capacity, is_host, joined_at, participant_count, now) = sqlx::query_as::<
            _,
            (
                DateTime<Utc>,
                i16,
                bool,
                Option<DateTime<Utc>>,
                i64,
                DateTime<Utc>,
            ),
        >(
            "SELECT m.starts_at, m.max_participants, m.host_id = $2, p.joined_at,
                    (SELECT count(t.meetup_id) FROM participations t WHERE t.meetup_id = m.id),
                    clock_timestamp()
                 FROM meetups m
                 LEFT JOIN participations p ON p.meetup_id = m.id AND p.user_id = $2
                 WHERE m.id = $1",
        )
        .bind(id)
        .bind(user)
        .fetch_one(&mut *tx)
        .await
        .map_err(storage_error)?;
        // Auch während des Wartens auf das Treffen kann ein Gültigkeitsfenster enden.
        self.sessions
            .revalidate_locked(&mut tx, actor, now)
            .await
            .map_err(auth_error)?;
        ParticipationSnapshot {
            starts_at,
            status: ParticipationStatus::from_membership(is_host, joined_at),
            capacity,
            participant_count,
        }
        .check(change, now)
        .map_err(ParticipationError::Conflict)?;

        let status = match change {
            ParticipationChange::Join => {
                sqlx::query("INSERT INTO participations (meetup_id, user_id, joined_at) VALUES ($1, $2, $3)")
                    .bind(id)
                    .bind(user)
                    .bind(now)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage_error)?;
                ParticipationStatus::Confirmed(now)
            }
            ParticipationChange::Withdraw => {
                sqlx::query("DELETE FROM participations WHERE meetup_id = $1 AND user_id = $2")
                    .bind(id)
                    .bind(user)
                    .execute(&mut *tx)
                    .await
                    .map_err(storage_error)?;
                ParticipationStatus::None
            }
        };
        tx.commit().await.map_err(storage_error)?;
        Ok(OwnParticipation {
            meetup_id: id,
            status,
        })
    }
}

fn storage_error(error: sqlx::Error) -> ParticipationError {
    auth_error(database_error(error))
}

fn auth_error(error: AuthError) -> ParticipationError {
    match error {
        AuthError::InvalidBearer => ParticipationError::InvalidBearer,
        AuthError::Unavailable => ParticipationError::Unavailable,
        _ => ParticipationError::Internal,
    }
}
