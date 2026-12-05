use std::future::Future;

use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::meetups::{DayWindow, MeetupDetail, MeetupKey, MeetupSummary};

#[derive(Default)]
pub struct MeetupFilters {
    pub kind: Option<String>,
    pub category: Option<String>,
    pub district: Option<String>,
    pub date: Option<String>,
    pub today: bool,
    pub limit: Option<u16>,
    pub after: Option<MeetupKey>,
}

pub struct UpcomingMeetupsQuery {
    pub now: DateTime<Utc>,
    pub kind: Option<String>,
    pub category: Option<String>,
    pub district: Option<String>,
    pub day: Option<DayWindow>,
    pub after: Option<MeetupKey>,
    pub fetch_limit: u16,
}

pub struct MeetupPage {
    pub items: Vec<MeetupSummary>,
    pub next: Option<MeetupKey>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeetupReadError {
    Invalid(&'static str),
    Unavailable,
    ReadFailed,
}

pub trait ListMeetups: Send + Sync {
    fn list_meetups(
        &self,
        filters: MeetupFilters,
    ) -> impl Future<Output = Result<MeetupPage, MeetupReadError>> + Send;
}

pub trait GetMeetup: Send + Sync {
    fn get_meetup(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<MeetupDetail>, MeetupReadError>> + Send;
}

pub trait MeetupRepository: Send + Sync {
    fn find_upcoming(
        &self,
        query: UpcomingMeetupsQuery,
    ) -> impl Future<Output = Result<Vec<MeetupSummary>, MeetupReadError>> + Send;

    fn find_detail(
        &self,
        id: Uuid,
    ) -> impl Future<Output = Result<Option<MeetupDetail>, MeetupReadError>> + Send;
}

pub trait GuestReadLimiter: Send + Sync {
    fn admit_guest_read(
        &self,
        source: std::net::IpAddr,
    ) -> impl Future<Output = Result<(), super::accounts::RateLimitError>> + Send;
}
