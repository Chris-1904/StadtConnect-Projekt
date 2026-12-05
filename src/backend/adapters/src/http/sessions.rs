use std::{net::IpAddr, sync::Arc};

use axum::{
    Json, Router,
    extract::{FromRequestParts, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header, request::Parts},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::json;
use stadtconnect_core::{
    domain::sessions::{Authenticated, SessionGrant},
    ports::{
        accounts::RegistrationError,
        sessions::{AuthError, AuthenticateBearer, LoginInput, ManageSessions},
    },
};
use zeroize::Zeroizing;

use super::registration::{
    Problem, RegistrationHttpConfig, method_not_allowed, parse_object, private_response, read_body,
    request_id, request_id_from_headers, require_json, require_no_query, single_header, text_field,
};

#[derive(Clone, Copy)]
pub enum CookieProfile {
    LoopbackHttp,
    Https,
}

impl CookieProfile {
    fn name(self) -> &'static str {
        match self {
            Self::LoopbackHttp => "stadtconnect_dev_restore",
            Self::Https => "__Host-stadtconnect_restore",
        }
    }

    fn set_cookie(self, secret: &str) -> HeaderValue {
        let secure = match self {
            Self::LoopbackHttp => "",
            Self::Https => "; Secure",
        };
        HeaderValue::from_str(&format!(
            "{}={secret}; Path=/; HttpOnly; SameSite=Strict; Max-Age=86400{secure}",
            self.name(),
        ))
        .expect("kanonisches Base64url-Cookie")
    }

    fn read_cookie(self, headers: &HeaderMap) -> Result<&str, Problem> {
        let mut secret = None;
        for value in headers.get_all(header::COOKIE) {
            for pair in value
                .to_str()
                .map_err(|_| Problem::NotRestorable)?
                .split(';')
            {
                if let Some((name, value)) = pair.trim_matches([' ', '\t']).split_once('=')
                    && name == self.name()
                    && secret.replace(value).is_some()
                {
                    return Err(Problem::NotRestorable);
                }
            }
        }
        secret.ok_or(Problem::NotRestorable)
    }
}

struct SessionHttpState<A> {
    sessions: Arc<A>,
    security: RegistrationHttpConfig,
    cookies: CookieProfile,
    host: String,
}

pub(super) fn routes<A: ManageSessions + 'static>(
    sessions: Arc<A>,
    security: RegistrationHttpConfig,
    cookies: CookieProfile,
    host: String,
) -> Router {
    Router::new()
        .route("/api/auth/login", post(login::<A>))
        .route("/api/auth/session/restore", post(restore::<A>))
        .route("/api/auth/logout", post(logout::<A>))
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(Arc::new(SessionHttpState {
            sessions,
            security,
            cookies,
            host,
        }))
}

/// Ein Router-State stellt den Authentifizierungsport für geschützte Handler bereit.
pub trait BearerState: Send + Sync {
    fn authenticator(&self) -> &impl AuthenticateBearer;
}

impl<A: AuthenticateBearer> BearerState for Arc<SessionHttpState<A>> {
    fn authenticator(&self) -> &impl AuthenticateBearer {
        self.sessions.as_ref()
    }
}

pub struct AuthenticatedBearer(pub Authenticated);

impl<S: BearerState> FromRequestParts<S> for AuthenticatedBearer {
    type Rejection = Response;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Response> {
        let authenticate = async {
            if !parts.headers.contains_key(header::AUTHORIZATION) {
                return Err(Problem::AuthRequired);
            }
            let value =
                single_header(&parts.headers, "authorization").ok_or(Problem::InvalidBearer)?;
            let (scheme, token) = value.split_once(' ').ok_or(Problem::InvalidBearer)?;
            if !scheme.eq_ignore_ascii_case("bearer") {
                return Err(Problem::InvalidBearer);
            }
            state
                .authenticator()
                .authenticate(token)
                .await
                .map(Self)
                .map_err(Problem::from)
        };
        authenticate
            .await
            .map_err(|problem| problem.respond(&request_id_from_headers(&parts.headers)))
    }
}

fn check_boundary<A>(state: &SessionHttpState<A>, request: &Request) -> Result<IpAddr, Problem> {
    if !state.security.accepts_origin(request.headers())
        || single_header(request.headers(), "host") != Some(&state.host)
    {
        return Err(Problem::Csrf);
    }
    state.security.source(request).ok_or(Problem::Unavailable)
}

async fn login<A: ManageSessions>(
    State(state): State<Arc<SessionHttpState<A>>>,
    request: Request,
) -> Response {
    let id = request_id(&request);
    let response = async {
        let source = check_boundary(&state, &request)?;
        state.sessions.admit_login(source).await?;
        require_no_query(&request)?;
        require_json(&request)?;
        let input = read_body(request, parse_login).await?;
        let grant = state.sessions.login(input).await?;
        let mut response = session_response(grant.access);
        response
            .headers_mut()
            .insert(header::SET_COOKIE, state.cookies.set_cookie(&grant.restore));
        Ok(response)
    };
    respond(&id, response.await)
}

async fn restore<A: ManageSessions>(
    State(state): State<Arc<SessionHttpState<A>>>,
    request: Request,
) -> Response {
    let id = request_id(&request);
    let response = async {
        let source = check_boundary(&state, &request)?;
        state.sessions.admit_restore(source).await?;
        require_no_query(&request)?;
        let restore = state
            .cookies
            .read_cookie(request.headers())
            .map(|value| Zeroizing::new(value.to_owned()));
        require_empty(request).await?;
        Ok(session_response(state.sessions.restore(&restore?).await?))
    };
    respond(&id, response.await)
}

async fn logout<A: ManageSessions>(
    State(state): State<Arc<SessionHttpState<A>>>,
    request: Request,
) -> Response {
    let id = request_id(&request);
    let response = async {
        check_boundary(&state, &request)?;
        // Die Browsergrenze wird vor jedem Lookup geprüft.
        let (mut parts, body) = request.into_parts();
        let AuthenticatedBearer(actor) =
            match AuthenticatedBearer::from_request_parts(&mut parts, &state).await {
                Ok(actor) => actor,
                Err(response) => return Ok(response),
            };
        let request = Request::from_parts(parts, body);
        require_no_query(&request)?;
        require_empty(request).await?;
        state.sessions.logout(actor).await?;
        // Kein Set-Cookie. Eine Antwort aus einem alten Tab darf kein neues Cookie löschen.
        Ok(private_response(StatusCode::NO_CONTENT.into_response()))
    };
    respond(&id, response.await)
}

fn respond(id: &str, result: Result<Response, Problem>) -> Response {
    result.unwrap_or_else(|problem| problem.respond(id))
}

async fn require_empty(request: Request) -> Result<(), Problem> {
    read_body(request, |body| {
        if body.is_empty() {
            Ok(())
        } else {
            Err(Problem::Malformed)
        }
    })
    .await
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LoginBody<'a> {
    #[serde(borrow)]
    email: Option<&'a serde_json::value::RawValue>,
    #[serde(borrow)]
    password: Option<&'a serde_json::value::RawValue>,
}

fn parse_login(body: &[u8]) -> Result<LoginInput, Problem> {
    let body: LoginBody = parse_object(body)?;
    Ok(LoginInput {
        email: text_field(body.email, "/email")?,
        password: Zeroizing::new(text_field(body.password, "/password")?),
    })
}

fn session_response(grant: SessionGrant) -> Response {
    let date = |time: chrono::DateTime<chrono::Utc>| {
        time.to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
    };
    private_response(
        Json(json!({
            "account": {
                "id": grant.session.account.id.as_uuid().to_string(),
                "displayName": grant.session.account.display_name.as_str()
            },
            "sessionId": grant.session.id.to_string(),
            "tokenType": "Bearer",
            "accessToken": grant.bearer.as_str(),
            "accessTokenExpiresAt": date(grant.session.bearer_expires_at),
            "sessionExpiresAt": date(grant.session.expires_at)
        }))
        .into_response(),
    )
}

impl From<AuthError> for Problem {
    fn from(error: AuthError) -> Self {
        match error {
            AuthError::Invalid(field) => Self::from(RegistrationError::Invalid(field)),
            AuthError::Credentials => Self::Credentials,
            AuthError::InvalidBearer => Self::InvalidBearer,
            AuthError::NotRestorable => Self::NotRestorable,
            AuthError::SessionLimit => Self::SessionLimit,
            AuthError::TokenLimit(seconds) => Self::TokenLimit(seconds),
            AuthError::RateLimited(seconds) => Self::RateLimited(seconds),
            AuthError::Unavailable => Self::Unavailable,
            AuthError::Internal => Self::Internal,
        }
    }
}

#[cfg(test)]
mod tests;
