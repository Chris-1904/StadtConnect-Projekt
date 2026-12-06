use chrono::{DateTime, Utc};
use sqlx::PgPool;
use stadtconnect_core::{
    domain::meetups::{MeetupDetail, MeetupKey, MeetupPlace, MeetupSummary},
    ports::{
        PlaceReadError,
        meetups::{MeetupReadError, MeetupRepository, UpcomingMeetupsQuery},
    },
};
use uuid::Uuid;

use super::{DATABASE_TIMEOUT, classify_read_error};

mod creation;
mod participations;
pub use creation::PostgresMeetupWriter;
pub use participations::PostgresParticipations;

pub struct PostgresMeetups {
    pool: PgPool,
}

impl PostgresMeetups {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct SummaryRow {
    id: Uuid,
    kind: String,
    category: String,
    title: String,
    place_id: String,
    place_name: String,
    district: String,
    starts_at: DateTime<Utc>,
    ends_at: Option<DateTime<Utc>>,
    max_participants: i16,
    participant_count: i64,
}

impl From<SummaryRow> for MeetupSummary {
    fn from(row: SummaryRow) -> Self {
        Self {
            key: MeetupKey {
                starts_at: row.starts_at,
                id: row.id,
            },
            kind: row.kind,
            category: row.category,
            title: row.title,
            place: MeetupPlace {
                id: row.place_id,
                name: row.place_name,
                district: row.district,
            },
            ends_at: row.ends_at,
            max_participants: row.max_participants,
            participant_count: row.participant_count,
        }
    }
}

#[derive(sqlx::FromRow)]
struct DetailRow {
    #[sqlx(flatten)]
    summary: SummaryRow,
    description: Option<String>,
    meeting_point: String,
    host_display_name: String,
    level: Option<String>,
    topic: Option<String>,
}

impl MeetupRepository for PostgresMeetups {
    async fn find_upcoming(
        &self,
        query: UpcomingMeetupsQuery,
    ) -> Result<Vec<MeetupSummary>, MeetupReadError> {
        let select = sqlx::query_as::<_, SummaryRow>(
            "SELECT m.id, m.kind, m.category, m.title, m.place_id, p.name AS place_name, p.district,
                    m.starts_at, m.ends_at, m.max_participants,
                    (SELECT count(t.meetup_id) FROM participations t WHERE t.meetup_id = m.id) AS participant_count
             FROM meetups m JOIN places p ON p.id = m.place_id
             WHERE m.starts_at > $1
               AND ($2::text IS NULL OR m.kind = $2)
               AND ($3::text IS NULL OR m.category = $3)
               AND ($4::text IS NULL OR p.district = $4)
               AND ($5::timestamptz IS NULL OR m.starts_at >= $5)
               AND ($6::timestamptz IS NULL OR m.starts_at < $6)
               AND ($7::timestamptz IS NULL OR (m.starts_at, m.id) > ($7, $8::uuid))
             ORDER BY m.starts_at, m.id LIMIT $9",
        )
        .bind(query.now - chrono::TimeDelta::nanoseconds(i64::from(query.now.timestamp_subsec_nanos() % 1000)))
        .bind(query.kind)
        .bind(query.category)
        .bind(query.district)
        .bind(query.day.as_ref().map(|day| day.start))
        .bind(query.day.map(|day| day.end))
        .bind(query.after.map(|key| key.starts_at))
        .bind(query.after.map(|key| key.id))
        .bind(i64::from(query.fetch_limit));
        let rows = tokio::time::timeout(DATABASE_TIMEOUT, select.fetch_all(&self.pool))
            .await
            .map_err(|_| MeetupReadError::Unavailable)?
            .map_err(read_error)?;
        Ok(rows.into_iter().map(MeetupSummary::from).collect())
    }

    async fn find_detail(&self, id: Uuid) -> Result<Option<MeetupDetail>, MeetupReadError> {
        let select = sqlx::query_as::<_, DetailRow>(DETAIL_SQL).bind(id);
        let row = tokio::time::timeout(DATABASE_TIMEOUT, select.fetch_optional(&self.pool))
            .await
            .map_err(|_| MeetupReadError::Unavailable)?
            .map_err(read_error)?;
        Ok(row.map(MeetupDetail::from))
    }
}

impl From<DetailRow> for MeetupDetail {
    fn from(row: DetailRow) -> Self {
        Self {
            summary: row.summary.into(),
            description: row.description,
            meeting_point: row.meeting_point,
            host_display_name: row.host_display_name,
            level: row.level,
            topic: row.topic,
        }
    }
}

const DETAIL_SQL: &str =
            "SELECT m.id, m.kind, m.category, m.title, m.place_id, p.name AS place_name, p.district,
                    m.starts_at, m.ends_at, m.max_participants,
                    (SELECT count(t.meetup_id) FROM participations t WHERE t.meetup_id = m.id) AS participant_count,
                    m.description, m.meeting_point, u.display_name AS host_display_name, m.level, m.topic
             FROM meetups m JOIN places p ON p.id = m.place_id JOIN users u ON u.id = m.host_id
             WHERE m.id = $1"
;

fn read_error(error: sqlx::Error) -> MeetupReadError {
    let transient = error
        .as_database_error()
        .and_then(|error| error.code())
        .is_some_and(|code| matches!(code.as_ref(), "55P03" | "57014"));
    if transient || classify_read_error(error) == PlaceReadError::Unavailable {
        MeetupReadError::Unavailable
    } else {
        MeetupReadError::ReadFailed
    }
}
