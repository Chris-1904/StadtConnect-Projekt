use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Query, Request, State, rejection::PathRejection},
    response::{IntoResponse, Response},
    routing::{any, get},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use chrono::{DateTime, Datelike, SecondsFormat, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use stadtconnect_core::{
    domain::meetups::{MeetupDetail, MeetupKey, MeetupSummary},
    ports::{
        accounts::RateLimitError,
        meetups::{GetMeetup, GuestReadLimiter, ListMeetups, MeetupFilters, MeetupReadError},
    },
};
use uuid::Uuid;

pub(super) mod creation;
pub(super) mod participations;

use super::registration::{
    Problem, RegistrationHttpConfig, not_found, private_response, request_id, require_no_query,
};

struct GuestState<M, G> {
    meetups: M,
    limiter: G,
    config: RegistrationHttpConfig,
}

pub(super) fn routes<M, G>(meetups: M, limiter: G, config: RegistrationHttpConfig) -> Router
where
    M: ListMeetups + GetMeetup + 'static,
    G: GuestReadLimiter + 'static,
{
    Router::new()
        .route("/api/meetups", get(list::<M, G>))
        .route("/api/meetups/{id}", get(detail::<M, G>))
        .route("/api/meetups/", any(not_found))
        .route("/api/meetups/{id}/{*path}", any(not_found))
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(Arc::new(GuestState {
            meetups,
            limiter,
            config,
        }))
}

async fn method_not_allowed(request: Request) -> Response {
    Problem::Method.respond(&request_id(&request))
}

impl<M, G: GuestReadLimiter> GuestState<M, G> {
    async fn admit(&self, source: Option<std::net::IpAddr>) -> Result<(), Problem> {
        let source = source.ok_or(Problem::Unavailable)?;
        self.limiter
            .admit_guest_read(source)
            .await
            .map_err(|error| match error {
                RateLimitError::Limited { retry_after } => Problem::RateLimited(retry_after),
                RateLimitError::Unavailable => Problem::Unavailable,
            })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ListQuery {
    #[serde(rename = "type")]
    kind: Option<String>,
    category: Option<String>,
    district: Option<String>,
    date: Option<String>,
    today: Option<bool>,
    limit: Option<u16>,
    cursor: Option<String>,
}

impl TryFrom<ListQuery> for MeetupFilters {
    type Error = Problem;

    fn try_from(query: ListQuery) -> Result<Self, Problem> {
        Ok(Self {
            kind: query.kind,
            category: query.category,
            district: query.district,
            date: query.date,
            today: query.today.unwrap_or(false),
            limit: query.limit,
            after: query.cursor.as_deref().map(decode_cursor).transpose()?,
        })
    }
}

async fn list<M: ListMeetups, G: GuestReadLimiter>(
    State(state): State<Arc<GuestState<M, G>>>,
    request: Request,
) -> Response {
    let id = request_id(&request);
    let source = state.config.source(&request);
    let result = async move {
        state.admit(source).await?;
        let Query(query) =
            Query::<ListQuery>::try_from_uri(request.uri()).map_err(|_| Problem::Malformed)?;
        let page = state.meetups.list_meetups(query.try_into()?).await?;
        Ok(json!({
            "items": page.items.iter().map(summary_json).collect::<Vec<_>>(),
            "nextCursor": page.next.map(encode_cursor)
        }))
    }
    .await;
    respond(result, &id)
}

async fn detail<M: GetMeetup, G: GuestReadLimiter>(
    State(state): State<Arc<GuestState<M, G>>>,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Response {
    let request_id = request_id(&request);
    let source = state.config.source(&request);
    let result = async move {
        state.admit(source).await?;
        require_no_query(&request)?;
        let id = meetup_id(path)?;
        let detail = state
            .meetups
            .get_meetup(id)
            .await?
            .ok_or(Problem::MeetupNotFound)?;
        Ok(detail_json(detail))
    }
    .await;
    respond(result, &request_id)
}

fn meetup_id(path: Result<Path<String>, PathRejection>) -> Result<Uuid, Problem> {
    let Path(raw) = path.map_err(|_| Problem::Malformed)?;
    Uuid::parse_str(&raw)
        .ok()
        .filter(|id| id.to_string() == raw)
        .ok_or(Problem::Malformed)
}

fn respond(result: Result<Value, Problem>, id: &str) -> Response {
    match result {
        Ok(body) => private_response(Json(body).into_response()),
        Err(error) => error.respond(id),
    }
}

impl From<MeetupReadError> for Problem {
    fn from(error: MeetupReadError) -> Self {
        match error {
            MeetupReadError::Invalid(field) => Self::QueryValidation(field),
            MeetupReadError::Unavailable => Self::Unavailable,
            MeetupReadError::ReadFailed => Self::Internal,
        }
    }
}

fn detail_json(item: MeetupDetail) -> Value {
    let mut detail = summary_json(&item.summary);
    detail["description"] = json!(item.description);
    detail["meetingPoint"] = json!(item.meeting_point);
    detail["host"] = json!({ "displayName": item.host_display_name });
    detail["level"] = json!(item.level);
    detail["topic"] = json!(item.topic);
    detail
}

fn summary_json(item: &MeetupSummary) -> Value {
    let utc = |time: DateTime<Utc>| time.to_rfc3339_opts(SecondsFormat::Micros, true);
    json!({
        "id": item.key.id.to_string(),
        "kind": item.kind,
        "category": item.category,
        "title": item.title,
        "place": { "id": item.place.id, "name": item.place.name, "district": item.place.district },
        "startsAt": utc(item.key.starts_at),
        "endsAt": item.ends_at.map(utc),
        "maxParticipants": item.max_participants,
        "availablePlaces": item.available_places()
    })
}

// Version 1: ein Versionsbyte, UTC-Mikrosekunden (big endian) und die 16 UUID-Bytes.
fn encode_cursor(key: MeetupKey) -> String {
    let mut bytes = [0; 25];
    bytes[0] = 1;
    bytes[1..9].copy_from_slice(&key.starts_at.timestamp_micros().to_be_bytes());
    bytes[9..].copy_from_slice(key.id.as_bytes());
    URL_SAFE_NO_PAD.encode(bytes)
}

fn decode_cursor(cursor: &str) -> Result<MeetupKey, Problem> {
    let invalid = || Problem::QueryValidation("/cursor");
    let mut decoded = [0; 25];
    if cursor.len() != 34
        || URL_SAFE_NO_PAD.decode_slice(cursor, &mut decoded).ok() != Some(decoded.len())
        || decoded[0] != 1
    {
        return Err(invalid());
    }
    let starts_at =
        DateTime::from_timestamp_micros(i64::from_be_bytes(decoded[1..9].try_into().unwrap()))
            .filter(|value| (1..=9999).contains(&value.year()))
            .ok_or_else(invalid)?;
    let id = Uuid::from_bytes(decoded[9..].try_into().unwrap());
    Ok(MeetupKey { starts_at, id })
}

#[cfg(test)]
mod tests;
