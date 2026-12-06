use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::{Deserialize, Deserializer};
use serde_json::value::RawValue;
use stadtconnect_core::{
    domain::meetups::creation::{CreationFieldError, MeetupCreationInput},
    ports::{
        accounts::RateLimitError,
        meetups::{CreateMeetup, MeetupCreationError, MeetupWriteLimiter},
        sessions::AuthenticateBearer,
    },
};

use super::detail_json;
use crate::http::{
    AuthenticatedBearer, BearerState,
    registration::{
        Problem, parse_object, private_response, read_body, request_id, require_json,
        require_no_query, text_field,
    },
};

struct CreationState<C, A, L> {
    create: C,
    auth: Arc<A>,
    limiter: L,
}

impl<C: CreateMeetup, A: AuthenticateBearer, L: MeetupWriteLimiter> BearerState
    for Arc<CreationState<C, A, L>>
{
    fn authenticator(&self) -> &impl AuthenticateBearer {
        self.auth.as_ref()
    }
}

pub(in crate::http) fn routes<C, A, L>(create: C, auth: Arc<A>, limiter: L) -> Router
where
    C: CreateMeetup + 'static,
    A: AuthenticateBearer + 'static,
    L: MeetupWriteLimiter + 'static,
{
    Router::new()
        .route("/api/meetups", post(create_meetup::<C, A, L>))
        .with_state(Arc::new(CreationState {
            create,
            auth,
            limiter,
        }))
}

async fn create_meetup<C: CreateMeetup, A: AuthenticateBearer, L: MeetupWriteLimiter>(
    State(state): State<Arc<CreationState<C, A, L>>>,
    AuthenticatedBearer(actor): AuthenticatedBearer,
    request: Request,
) -> Response {
    let request_id = request_id(&request);
    let result = async {
        state
            .limiter
            .admit_meetup_write(actor.user_id())
            .await
            .map_err(|error| match error {
                RateLimitError::Limited { retry_after } => Problem::RateLimited(retry_after),
                RateLimitError::Unavailable => Problem::Unavailable,
            })?;
        require_no_query(&request)?;
        require_json(&request)?;
        let input = read_body(request, parse_creation).await?;
        let detail = state.create.create_meetup(actor, input).await?;
        let location = format!("/api/meetups/{}", detail.summary.key.id);
        let location = HeaderValue::from_str(&location).expect("Pfad mit UUID ist ASCII");
        Ok(private_response(
            (
                StatusCode::CREATED,
                [(header::LOCATION, location)],
                Json(detail_json(detail)),
            )
                .into_response(),
        ))
    }
    .await;
    result.unwrap_or_else(|problem: Problem| problem.respond(&request_id))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct CreationBody<'a> {
    #[serde(borrow)]
    kind: Option<&'a RawValue>,
    #[serde(borrow)]
    category: Option<&'a RawValue>,
    #[serde(borrow)]
    title: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "present_value")]
    description: Option<&'a RawValue>,
    #[serde(borrow)]
    place_id: Option<&'a RawValue>,
    #[serde(borrow)]
    starts_at: Option<&'a RawValue>,
    #[serde(borrow)]
    ends_at: Option<&'a RawValue>,
    #[serde(borrow)]
    meeting_point: Option<&'a RawValue>,
    #[serde(borrow)]
    max_participants: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "present_value")]
    level: Option<&'a RawValue>,
    #[serde(borrow, default, deserialize_with = "present_value")]
    topic: Option<&'a RawValue>,
}

fn present_value<'de, D: Deserializer<'de>>(parser: D) -> Result<Option<&'de RawValue>, D::Error> {
    // Diese Felder dürfen fehlen, aber anders als endsAt keinen null-Wert enthalten.
    <&RawValue>::deserialize(parser).map(Some)
}

fn parse_creation(bytes: &[u8]) -> Result<MeetupCreationInput, Problem> {
    let body: CreationBody = parse_object(bytes)?;
    let capacity = body
        .max_participants
        .ok_or_else(|| field_problem(CreationFieldError::Required("/maxParticipants")))?;
    let max_participants = serde_json::from_str(capacity.get())
        .map_err(|_| field_problem(CreationFieldError::Format("/maxParticipants")))?;
    let optional_text = |value: Option<&RawValue>, field| {
        value
            .map(|value| text_field(Some(value), field))
            .transpose()
    };
    Ok(MeetupCreationInput {
        kind: text_field(body.kind, "/kind")?,
        category: text_field(body.category, "/category")?,
        title: text_field(body.title, "/title")?,
        description: optional_text(body.description, "/description")?,
        place_id: text_field(body.place_id, "/placeId")?,
        starts_at: text_field(body.starts_at, "/startsAt")?,
        ends_at: optional_text(body.ends_at, "/endsAt")?,
        meeting_point: text_field(body.meeting_point, "/meetingPoint")?,
        max_participants,
        level: optional_text(body.level, "/level")?,
        topic: optional_text(body.topic, "/topic")?,
    })
}

impl From<MeetupCreationError> for Problem {
    fn from(error: MeetupCreationError) -> Self {
        match error {
            MeetupCreationError::Invalid(field) => field_problem(field),
            MeetupCreationError::InvalidBearer => Self::InvalidBearer,
            MeetupCreationError::Unavailable => Self::Unavailable,
            MeetupCreationError::Internal => Self::Internal,
        }
    }
}

fn field_problem(error: CreationFieldError) -> Problem {
    use CreationFieldError::*;
    let (field, code, message) = match error {
        Required(field) => (field, "REQUIRED", "Dieses Feld ist erforderlich."),
        Format(field) => (field, "INVALID_FORMAT", "Der Feldwert ist ungültig."),
        Range(field) => (
            field,
            "OUT_OF_RANGE",
            "Der Feldwert liegt außerhalb der zulässigen Grenzen.",
        ),
        Unexpected(field) => (
            field,
            "UNKNOWN_FIELD",
            "Dieses Feld ist für die Treffensart unzulässig.",
        ),
        PlaceNotFound => (
            "/placeId",
            "PLACE_NOT_FOUND",
            "Der Katalogort wurde nicht gefunden.",
        ),
        CategoryMismatch => (
            "/category",
            "CATEGORY_MISMATCH",
            "Die Kategorie passt nicht zu Treffensart oder Ort.",
        ),
        StartNotInFuture => (
            "/startsAt",
            "START_NOT_IN_FUTURE",
            "Der Beginn muss in der Zukunft liegen.",
        ),
        EndNotAfterStart => (
            "/endsAt",
            "END_NOT_AFTER_START",
            "Das Ende muss nach dem Beginn liegen.",
        ),
    };
    Problem::Validation(field, code, message)
}
