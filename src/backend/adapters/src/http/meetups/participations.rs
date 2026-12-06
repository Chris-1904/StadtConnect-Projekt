use std::sync::Arc;

use axum::{
    Json, Router,
    extract::{Path, Request, State, rejection::PathRejection},
    http::{HeaderValue, Method, StatusCode, header},
    response::{IntoResponse, Response},
    routing::{get, post},
};
use chrono::SecondsFormat;
use serde_json::{Value, json};
use stadtconnect_core::{
    domain::participations::{OwnParticipation, ParticipationConflict, ParticipationStatus},
    ports::{
        accounts::RateLimitError,
        meetups::MeetupWriteLimiter,
        participations::{ManageParticipation, ParticipationError},
        sessions::AuthenticateBearer,
    },
};

use super::{meetup_id, method_not_allowed, respond};
use crate::http::{
    AuthenticatedBearer, BearerState,
    registration::{Problem, private_response, request_id, require_empty, require_no_query},
};

struct ParticipationState<P, A, L> {
    participation: P,
    auth: Arc<A>,
    limiter: L,
}

impl<P: ManageParticipation, A: AuthenticateBearer, L: MeetupWriteLimiter> BearerState
    for Arc<ParticipationState<P, A, L>>
{
    fn authenticator(&self) -> &impl AuthenticateBearer {
        self.auth.as_ref()
    }
}

pub(in crate::http) fn routes<P, A, L>(participation: P, auth: Arc<A>, limiter: L) -> Router
where
    P: ManageParticipation + 'static,
    A: AuthenticateBearer + 'static,
    L: MeetupWriteLimiter + 'static,
{
    Router::new()
        .route("/api/meetups/{id}/participants", post(write::<P, A, L>))
        .route(
            "/api/meetups/{id}/participants/me",
            get(read::<P, A, L>).delete(write::<P, A, L>),
        )
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(Arc::new(ParticipationState {
            participation,
            auth,
            limiter,
        }))
}

async fn read<P: ManageParticipation, A: AuthenticateBearer, L: MeetupWriteLimiter>(
    State(state): State<Arc<ParticipationState<P, A, L>>>,
    AuthenticatedBearer(actor): AuthenticatedBearer,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Response {
    let request_id = request_id(&request);
    let result = async move {
        require_no_query(&request)?;
        let own = state.participation.get_own(actor, meetup_id(path)?).await?;
        Ok(participation_json(own))
    }
    .await;
    respond(result, &request_id)
}

async fn write<P: ManageParticipation, A: AuthenticateBearer, L: MeetupWriteLimiter>(
    State(state): State<Arc<ParticipationState<P, A, L>>>,
    AuthenticatedBearer(actor): AuthenticatedBearer,
    path: Result<Path<String>, PathRejection>,
    request: Request,
) -> Response {
    let request_id = request_id(&request);
    let joining = request.method() == Method::POST;
    let result = async move {
        state
            .limiter
            .admit_meetup_write(actor.user_id())
            .await
            .map_err(|error| match error {
                RateLimitError::Limited { retry_after } => Problem::RateLimited(retry_after),
                RateLimitError::Unavailable => Problem::Unavailable,
            })?;
        require_no_query(&request)?;
        let id = meetup_id(path)?;
        require_empty(request).await?;
        if joining {
            let own = state.participation.join(actor, id).await?;
            let location = format!("/api/meetups/{id}/participants/me");
            let location = HeaderValue::from_str(&location).expect("Pfad mit UUID ist ASCII");
            Ok(private_response(
                (
                    StatusCode::CREATED,
                    [(header::LOCATION, location)],
                    Json(participation_json(own)),
                )
                    .into_response(),
            ))
        } else {
            state.participation.withdraw(actor, id).await?;
            Ok(private_response(StatusCode::NO_CONTENT.into_response()))
        }
    }
    .await;
    result.unwrap_or_else(|problem: Problem| problem.respond(&request_id))
}

fn participation_json(own: OwnParticipation) -> Value {
    let (status, joined_at) = match own.status {
        ParticipationStatus::Host(time) => ("host", Some(time)),
        ParticipationStatus::Confirmed(time) => ("confirmed", Some(time)),
        ParticipationStatus::None => ("none", None),
    };
    json!({
        "meetupId": own.meetup_id.to_string(),
        "status": status,
        "joinedAt": joined_at.map(|time| time.to_rfc3339_opts(SecondsFormat::Micros, true)),
    })
}

impl From<ParticipationError> for Problem {
    fn from(error: ParticipationError) -> Self {
        match error {
            ParticipationError::NotFound => Self::MeetupNotFound,
            ParticipationError::InvalidBearer => Self::InvalidBearer,
            ParticipationError::Conflict(ParticipationConflict::Started) => Self::MeetupStarted,
            ParticipationError::Conflict(ParticipationConflict::AlreadyJoined) => {
                Self::AlreadyJoined
            }
            ParticipationError::Conflict(ParticipationConflict::Full) => Self::MeetupFull,
            ParticipationError::Conflict(ParticipationConflict::HostWithdrawal) => {
                Self::HostWithdrawal
            }
            ParticipationError::Unavailable => Self::Unavailable,
            ParticipationError::Internal => Self::Internal,
        }
    }
}
