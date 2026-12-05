use chrono::{DateTime, Utc};
use sqlx::PgPool;
use stadtconnect_core::{
    domain::{
        meetups::{MeetupDetail, creation::NewMeetup},
        sessions::Authenticated,
    },
    ports::{
        meetups::{MeetupCreationError, MeetupWriter},
        sessions::AuthError,
    },
};
use uuid::Uuid;

use super::{DATABASE_TIMEOUT, DETAIL_SQL, DetailRow};
use crate::postgres::{PostgresSessions, sessions::database_error};

pub struct PostgresMeetupWriter {
    pool: PgPool,
    sessions: PostgresSessions,
}

impl PostgresMeetupWriter {
    pub fn new(pool: PgPool, sessions: PostgresSessions) -> Self {
        Self { pool, sessions }
    }
}

impl MeetupWriter for PostgresMeetupWriter {
    async fn insert_meetup(
        &self,
        actor: Authenticated,
        meetup: NewMeetup,
    ) -> Result<MeetupDetail, MeetupCreationError> {
        tokio::time::timeout(DATABASE_TIMEOUT, self.insert(&actor, meetup))
            .await
            .map_err(|_| MeetupCreationError::Unavailable)?
    }
}

impl PostgresMeetupWriter {
    async fn insert(
        &self,
        actor: &Authenticated,
        meetup: NewMeetup,
    ) -> Result<MeetupDetail, MeetupCreationError> {
        let mut tx = self.pool.begin().await.map_err(write_error)?;
        self.sessions
            .lock_and_revalidate(&mut tx, actor)
            .await
            .map_err(auth_error)?;

        let categories: Option<Vec<String>> =
            sqlx::query_scalar("SELECT categories FROM places WHERE id = $1 AND real")
                .bind(&meetup.place_id)
                .fetch_optional(&mut *tx)
                .await
                .map_err(write_error)?;
        meetup.check_place(categories.as_deref())?;

        let now: DateTime<Utc> = sqlx::query_scalar("SELECT clock_timestamp()")
            .fetch_one(&mut *tx)
            .await
            .map_err(write_error)?;
        meetup.check_start(now)?;

        let id = Uuid::new_v4();
        let host_id = actor.user_id().as_uuid();
        sqlx::query(
            "INSERT INTO meetups (id, host_id, place_id, kind, category, title, description,
                starts_at, ends_at, meeting_point, max_participants, level, topic, created_at)
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)",
        )
        .bind(id)
        .bind(host_id)
        .bind(meetup.place_id)
        .bind(meetup.kind)
        .bind(meetup.category)
        .bind(meetup.title)
        .bind(meetup.description)
        .bind(meetup.starts_at)
        .bind(meetup.ends_at)
        .bind(meetup.meeting_point)
        .bind(meetup.max_participants)
        .bind(meetup.level)
        .bind(meetup.topic)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(write_error)?;
        sqlx::query(
            "INSERT INTO participations (meetup_id, user_id, joined_at) VALUES ($1, $2, $3)",
        )
        .bind(id)
        .bind(host_id)
        .bind(now)
        .execute(&mut *tx)
        .await
        .map_err(write_error)?;
        let detail = sqlx::query_as::<_, DetailRow>(DETAIL_SQL)
            .bind(id)
            .fetch_one(&mut *tx)
            .await
            .map_err(write_error)?;
        tx.commit().await.map_err(write_error)?;
        Ok(detail.into())
    }
}

fn auth_error(error: AuthError) -> MeetupCreationError {
    match error {
        AuthError::InvalidBearer => MeetupCreationError::InvalidBearer,
        AuthError::Unavailable => MeetupCreationError::Unavailable,
        _ => MeetupCreationError::Internal,
    }
}

fn write_error(error: sqlx::Error) -> MeetupCreationError {
    auth_error(database_error(error))
}
