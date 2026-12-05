use std::net::IpAddr;

use axum::{
    body::{Body, to_bytes},
    extract::ConnectInfo,
    http::{Method, Request, StatusCode, header},
};
use stadtconnect_core::{domain::meetups::MeetupDetail, ports::meetups::MeetupPage};
use tower::ServiceExt;

use super::*;

struct FailedRead(MeetupReadError);
struct Quota(Option<u64>);

impl ListMeetups for FailedRead {
    async fn list_meetups(&self, _: MeetupFilters) -> Result<MeetupPage, MeetupReadError> {
        Err(self.0)
    }
}

impl GetMeetup for FailedRead {
    async fn get_meetup(&self, _: Uuid) -> Result<Option<MeetupDetail>, MeetupReadError> {
        Err(self.0)
    }
}

impl GuestReadLimiter for Quota {
    async fn admit_guest_read(&self, _: IpAddr) -> Result<(), RateLimitError> {
        match self.0 {
            Some(retry_after) => Err(RateLimitError::Limited { retry_after }),
            None => Ok(()),
        }
    }
}

#[test]
fn cursor_is_versioned_and_preserves_microseconds_and_uuid_ordering_key() {
    let key = MeetupKey {
        id: Uuid::from_u128(42),
        starts_at: "2026-10-25T01:30:00.123456Z".parse().unwrap(),
    };
    let cursor = encode_cursor(key);
    assert_eq!(decode_cursor(&cursor).ok(), Some(key));
    let mut invalid = [0; 25];
    invalid[0] = 2;
    assert!(decode_cursor(&URL_SAFE_NO_PAD.encode(invalid)).is_err());
    invalid[0] = 1;
    invalid[1..9].copy_from_slice(&i64::MAX.to_be_bytes());
    assert!(decode_cursor(&URL_SAFE_NO_PAD.encode(invalid)).is_err());
    assert!(decode_cursor(&"a".repeat(193)).is_err());
    assert!(decode_cursor(&format!("{cursor}=")).is_err());
}

#[tokio::test]
async fn router_maps_errors_and_head_suppresses_every_body() {
    for (error, quota, status, code) in [
        (
            MeetupReadError::Unavailable,
            None,
            StatusCode::SERVICE_UNAVAILABLE,
            "SERVICE_UNAVAILABLE",
        ),
        (
            MeetupReadError::ReadFailed,
            None,
            StatusCode::INTERNAL_SERVER_ERROR,
            "INTERNAL_ERROR",
        ),
        (
            MeetupReadError::ReadFailed,
            Some(12),
            StatusCode::TOO_MANY_REQUESTS,
            "RATE_LIMITED",
        ),
    ] {
        let app = super::super::with_public_meetups(
            Router::new(),
            FailedRead(error),
            Quota(quota),
            RegistrationHttpConfig::new("http://127.0.0.1:8000".into(), None),
        );
        for method in [Method::GET, Method::HEAD] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri("/api/meetups")
                        .method(method.clone())
                        .extension(ConnectInfo(
                            "127.0.0.1:1000".parse::<std::net::SocketAddr>().unwrap(),
                        ))
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), status);
            assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
            assert_eq!(
                response.headers()[header::CONTENT_TYPE],
                "application/problem+json"
            );
            if quota.is_some() {
                assert_eq!(response.headers()[header::RETRY_AFTER], "12");
            }
            let request_id = response.headers()["x-request-id"]
                .to_str()
                .unwrap()
                .to_owned();
            assert_eq!(Uuid::parse_str(&request_id).unwrap().get_version_num(), 4);
            let body = to_bytes(response.into_body(), 8192).await.unwrap();
            if method == Method::HEAD {
                assert!(body.is_empty());
            } else {
                let body: Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(body["requestId"], request_id);
                assert_eq!(body["code"], code);
            }
        }
    }
}
