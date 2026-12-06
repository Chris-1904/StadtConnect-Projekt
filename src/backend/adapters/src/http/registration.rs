use std::{
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use axum::{
    Json, Router,
    body::to_bytes,
    extract::{ConnectInfo, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{IntoResponse, Response},
    routing::post,
};
use serde::Deserialize;
use serde_json::{Value, json, value::RawValue};
use stadtconnect_core::{
    domain::accounts::FieldError,
    ports::accounts::{RegisterAccount, RegistrationError, RegistrationInput},
};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

use super::observability::REQUEST_ID_HEADER;

const MAX_BODY_BYTES: usize = 8 * 1024;
const BODY_TIMEOUT: Duration = Duration::from_secs(5);
const INTENT_HEADER: &str = "x-stadtconnect-intent";
const PROXY_HEADER: &str = "x-stadtconnect-proxy-key";
const SOURCE_HEADER: &str = "x-forwarded-for";

#[derive(Clone)]
pub struct RegistrationHttpConfig {
    origin: String,
    proxy_key: Option<Zeroizing<String>>,
}

impl RegistrationHttpConfig {
    pub fn new(origin: String, proxy_key: Option<Zeroizing<String>>) -> Self {
        Self { origin, proxy_key }
    }

    pub(super) fn accepts_origin(&self, headers: &HeaderMap) -> bool {
        single_header(headers, "origin") == Some(self.origin.as_str())
            && single_header(headers, INTENT_HEADER) == Some("same-origin")
            && (!headers.contains_key("sec-fetch-site")
                || single_header(headers, "sec-fetch-site") == Some("same-origin"))
    }

    pub(super) fn source(&self, request: &Request) -> Option<IpAddr> {
        if let (Some(key), Some(presented)) = (
            &self.proxy_key,
            single_header(request.headers(), PROXY_HEADER),
        ) && bool::from(key.as_bytes().ct_eq(presented.as_bytes()))
        {
            return single_header(request.headers(), SOURCE_HEADER)?
                .parse()
                .ok();
        }
        let peer = request
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()?
            .0
            .ip();
        if self.proxy_key.is_some() && !peer.to_canonical().is_loopback() {
            return None;
        }
        Some(peer)
    }
}

pub(super) fn single_header<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let values = headers.get_all(name);
    let mut values = values.iter();
    let value = values.next()?.to_str().ok()?;
    if values.next().is_some() {
        return None;
    }
    Some(value)
}

struct RegistrationState<R> {
    use_case: R,
    config: RegistrationHttpConfig,
}

pub(super) fn routes<R: RegisterAccount + 'static>(
    use_case: R,
    config: RegistrationHttpConfig,
) -> Router {
    Router::new()
        .route("/api/auth/register", post(register::<R>))
        .route("/api/auth", axum::routing::any(not_found))
        .route("/api/auth/", axum::routing::any(not_found))
        .route("/api/auth/{*path}", axum::routing::any(not_found))
        .method_not_allowed_fallback(method_not_allowed)
        .with_state(Arc::new(RegistrationState { use_case, config }))
}

async fn register<R: RegisterAccount>(
    State(state): State<Arc<RegistrationState<R>>>,
    request: Request,
) -> Response {
    let id = request_id(&request);
    match register_request(&state, request).await {
        Ok(account) => private_response((StatusCode::CREATED, Json(account)).into_response()),
        Err(problem) => problem.respond(&id),
    }
}

async fn register_request<R: RegisterAccount>(
    state: &RegistrationState<R>,
    request: Request,
) -> Result<Value, Problem> {
    if !state.config.accepts_origin(request.headers()) {
        return Err(Problem::Csrf);
    }
    let source = state.config.source(&request).ok_or(Problem::Unavailable)?;
    state
        .use_case
        .admit_client(source)
        .await
        .map_err(Problem::from)?;

    require_no_query(&request)?;
    require_json(&request)?;
    let input = read_body(request, parse_input).await?;
    let account = state
        .use_case
        .register(input)
        .await
        .map_err(Problem::from)?;
    Ok(json!({
        "id": account.id.as_uuid().to_string(),
        "displayName": account.display_name.as_str(),
        "createdAt": account.created_at.to_rfc3339_opts(chrono::SecondsFormat::Micros, true)
    }))
}

pub(super) fn require_no_query(request: &Request) -> Result<(), Problem> {
    if request.uri().query().is_some() {
        return Err(Problem::Malformed);
    }
    Ok(())
}

pub(super) fn require_json(request: &Request) -> Result<(), Problem> {
    check_content_length(request)?;
    let is_json = single_header(request.headers(), "content-type")
        .and_then(|value| value.parse::<mime::Mime>().ok())
        .is_some_and(|value| value.essence_str() == "application/json");
    if !is_json {
        return Err(Problem::MediaType);
    }
    Ok(())
}

fn check_content_length(request: &Request) -> Result<(), Problem> {
    if single_header(request.headers(), "content-length")
        .and_then(|length| length.parse::<u64>().ok())
        .is_some_and(|length| length > MAX_BODY_BYTES as u64)
    {
        return Err(Problem::TooLarge);
    }
    Ok(())
}

pub(super) async fn require_empty(request: Request) -> Result<(), Problem> {
    read_body(request, |body| {
        if body.is_empty() {
            Ok(())
        } else {
            Err(Problem::Malformed)
        }
    })
    .await
}

pub(super) async fn read_body<T>(
    request: Request,
    parse: impl FnOnce(&[u8]) -> Result<T, Problem>,
) -> Result<T, Problem> {
    check_content_length(&request)?;
    let body = tokio::time::timeout(BODY_TIMEOUT, to_bytes(request.into_body(), MAX_BODY_BYTES))
        .await
        .map_err(|_| Problem::Malformed)?
        .map_err(|error| {
            if std::error::Error::source(&error)
                .is_some_and(|cause| cause.is::<http_body_util::LengthLimitError>())
            {
                Problem::TooLarge
            } else {
                Problem::Malformed
            }
        })?;
    let result = parse(&body);
    if let Ok(mut owned) = body.try_into_mut() {
        zeroize::Zeroize::zeroize(&mut owned[..]);
    }
    result
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct RegistrationBody<'a> {
    #[serde(borrow)]
    display_name: Option<&'a RawValue>,
    #[serde(borrow)]
    email: Option<&'a RawValue>,
    #[serde(borrow)]
    birth_date: Option<&'a RawValue>,
    #[serde(borrow)]
    password: Option<&'a RawValue>,
}

fn parse_input(body: &[u8]) -> Result<RegistrationInput, Problem> {
    let body: RegistrationBody = parse_object(body)?;
    Ok(RegistrationInput {
        display_name: text_field(body.display_name, "/displayName")?,
        email: text_field(body.email, "/email")?,
        birth_date: text_field(body.birth_date, "/birthDate")?,
        password: Zeroizing::new(text_field(body.password, "/password")?),
    })
}

pub(super) fn parse_object<'a, T: Deserialize<'a>>(body: &'a [u8]) -> Result<T, Problem> {
    // Ein Objekt verhindert, dass Serde die Felder positionsbezogen als Array einliest.
    if body
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
        != Some(b'{')
    {
        return Err(Problem::Malformed);
    }
    serde_json::from_slice(body).map_err(|_| Problem::Malformed)
}

pub(super) fn text_field(value: Option<&RawValue>, field: &'static str) -> Result<String, Problem> {
    let value = value.ok_or(Problem::Validation(
        field,
        "REQUIRED",
        "Dieses Feld ist erforderlich.",
    ))?;
    serde_json::from_str(value.get()).map_err(|_| {
        Problem::Validation(field, "INVALID_FORMAT", "Dieses Feld muss Text enthalten.")
    })
}

pub(super) async fn method_not_allowed(request: Request) -> Response {
    let mut response = Problem::Method.respond(&request_id(&request));
    response
        .headers_mut()
        .insert(header::ALLOW, HeaderValue::from_static("POST"));
    response
}

pub(super) async fn not_found(request: Request) -> Response {
    Problem::NotFound.respond(&request_id(&request))
}

pub(super) fn request_id(request: &Request) -> String {
    request_id_from_headers(request.headers())
}

pub(super) fn request_id_from_headers(headers: &HeaderMap) -> String {
    headers[REQUEST_ID_HEADER]
        .to_str()
        .expect("serverseitige UUID als ASCII")
        .to_owned()
}

pub(super) fn private_response(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response.headers_mut().insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    response
}

pub(super) enum Problem {
    Malformed,
    Validation(&'static str, &'static str, &'static str),
    QueryValidation(&'static str),
    MeetupNotFound,
    MeetupStarted,
    AlreadyJoined,
    MeetupFull,
    HostWithdrawal,
    Csrf,
    NotFound,
    Method,
    Conflict,
    TooLarge,
    MediaType,
    RateLimited(u64),
    TokenLimit(u64),
    SessionLimit,
    Credentials,
    NotRestorable,
    AuthRequired,
    InvalidBearer,
    Internal,
    Unavailable,
}

impl Problem {
    pub(super) fn respond(self, request_id: &str) -> Response {
        let (status, code, title) = match &self {
            Self::Malformed => (400, "MALFORMED_REQUEST", "Ungültige Anfrage"),
            Self::Validation(..) | Self::QueryValidation(_) => {
                (400, "VALIDATION_FAILED", "Ungültige Eingabe")
            }
            Self::Csrf => (403, "CSRF_REJECTED", "Anfrage abgelehnt"),
            Self::NotFound => (404, "NOT_FOUND", "Ressource nicht gefunden"),
            Self::MeetupNotFound => (404, "MEETUP_NOT_FOUND", "Treffen nicht gefunden"),
            Self::MeetupStarted => (409, "MEETUP_STARTED", "Treffen bereits begonnen"),
            Self::AlreadyJoined => (409, "ALREADY_JOINED", "Teilnahme bereits bestätigt"),
            Self::MeetupFull => (409, "MEETUP_FULL", "Treffen ausgebucht"),
            Self::HostWithdrawal => (
                403,
                "HOST_WITHDRAWAL_FORBIDDEN",
                "Host-Teilnahme ist erforderlich",
            ),
            Self::Method => (405, "METHOD_NOT_ALLOWED", "Methode nicht erlaubt"),
            Self::Conflict => (409, "EMAIL_ALREADY_REGISTERED", "Registrierungskonflikt"),
            Self::TooLarge => (413, "PAYLOAD_TOO_LARGE", "Anfrage zu groß"),
            Self::MediaType => (415, "UNSUPPORTED_MEDIA_TYPE", "Medientyp nicht unterstützt"),
            Self::RateLimited(_) => (429, "RATE_LIMITED", "Zu viele Anfragen"),
            Self::TokenLimit(_) => (
                429,
                "ACCESS_TOKEN_LIMIT_REACHED",
                "Zugangstokenlimit erreicht",
            ),
            Self::SessionLimit => (409, "SESSION_LIMIT_REACHED", "Sitzungslimit erreicht"),
            Self::Credentials => (401, "AUTH_INVALID_CREDENTIALS", "Ungültige Zugangsdaten"),
            Self::NotRestorable => (
                401,
                "SESSION_NOT_RESTORABLE",
                "Sitzung abgelaufen oder ungültig",
            ),
            Self::AuthRequired => (401, "AUTH_REQUIRED", "Bearer erforderlich"),
            Self::InvalidBearer => (401, "AUTH_INVALID_TOKEN", "Ungültiger Bearer"),
            Self::Internal => (500, "INTERNAL_ERROR", "Interner Fehler"),
            Self::Unavailable => (503, "SERVICE_UNAVAILABLE", "Dienst derzeit nicht verfügbar"),
        };
        let slug = code.to_ascii_lowercase().replace('_', "-");
        let mut body = json!({
            "type": format!("urn:stadtconnect:problem:{slug}"),
            "title": title,
            "status": status,
            "code": code,
            "requestId": request_id
        });
        if let Self::Validation(field, code, message) = self {
            body["errors"] =
                json!([{"location": "body", "field": field, "code": code, "message": message}]);
        }
        if let Self::QueryValidation(field) = self {
            body["errors"] = json!([{
                "location": "query", "field": field, "code": "INVALID_VALUE",
                "message": "Der Filterwert ist ungültig."
            }]);
        }
        let mut response = private_response(
            (
                StatusCode::from_u16(status).expect("fester HTTP-Status"),
                [(header::CONTENT_TYPE, "application/problem+json")],
                Json(body),
            )
                .into_response(),
        );
        if let Self::RateLimited(seconds) | Self::TokenLimit(seconds) = self {
            response.headers_mut().insert(
                header::RETRY_AFTER,
                HeaderValue::from_str(&seconds.to_string()).expect("Sekunden sind ASCII"),
            );
        }
        let challenge = match self {
            Self::Credentials => Some(r#"StadtConnect-Credentials realm="stadtconnect""#),
            Self::NotRestorable => Some(r#"StadtConnect-Session realm="stadtconnect""#),
            Self::AuthRequired => Some(r#"Bearer realm="stadtconnect""#),
            Self::InvalidBearer => Some(r#"Bearer realm="stadtconnect", error="invalid_token""#),
            _ => None,
        };
        if let Some(challenge) = challenge {
            response.headers_mut().insert(
                header::WWW_AUTHENTICATE,
                HeaderValue::from_static(challenge),
            );
        }
        response
    }
}

impl From<RegistrationError> for Problem {
    fn from(error: RegistrationError) -> Self {
        match error {
            RegistrationError::Invalid(error) => match error {
                FieldError::DisplayNameLength => Self::Validation(
                    "/displayName",
                    "OUT_OF_RANGE",
                    "Der Anzeigename muss 1 bis 80 Zeichen enthalten.",
                ),
                FieldError::DisplayNameFormat => Self::Validation(
                    "/displayName",
                    "INVALID_FORMAT",
                    "Steuerzeichen sind im Anzeigenamen unzulässig.",
                ),
                FieldError::EmailFormat => Self::Validation(
                    "/email",
                    "INVALID_FORMAT",
                    "Die E-Mail-Adresse ist ungültig.",
                ),
                FieldError::EmailDomain => Self::Validation(
                    "/email",
                    "EMAIL_DOMAIN_NOT_ALLOWED",
                    "Diese E-Mail-Domain ist nicht zugelassen.",
                ),
                FieldError::BirthDateFormat => Self::Validation(
                    "/birthDate",
                    "INVALID_FORMAT",
                    "Ein gültiges Kalenderdatum ist erforderlich.",
                ),
                FieldError::BirthDateInFuture => Self::Validation(
                    "/birthDate",
                    "BIRTH_DATE_IN_FUTURE",
                    "Das Geburtsdatum liegt in der Zukunft.",
                ),
                FieldError::MinimumAge => Self::Validation(
                    "/birthDate",
                    "MINIMUM_AGE_NOT_MET",
                    "Das Mindestalter beträgt 18 Jahre.",
                ),
                FieldError::PasswordLength => Self::Validation(
                    "/password",
                    "PASSWORD_LENGTH_INVALID",
                    "Das Passwort muss 15 bis 128 Zeichen enthalten.",
                ),
            },
            RegistrationError::Conflict => Self::Conflict,
            RegistrationError::RateLimited { retry_after } => Self::RateLimited(retry_after),
            RegistrationError::Unavailable => Self::Unavailable,
            RegistrationError::Internal => Self::Internal,
        }
    }
}

#[cfg(test)]
mod tests;
