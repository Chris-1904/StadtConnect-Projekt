use std::sync::Mutex;

use chrono::{DateTime, Utc};

use super::*;
use crate::domain::meetups::{MeetupKey, MeetupPlace, MeetupSummary};

struct FixedClock(&'static str);

impl Clock for FixedClock {
    fn now(&self) -> DateTime<Utc> {
        self.0.parse().unwrap()
    }
}

#[derive(Default)]
struct Repository {
    query: Mutex<Option<UpcomingMeetupsQuery>>,
    items: Mutex<Vec<MeetupSummary>>,
}

impl MeetupRepository for Repository {
    async fn find_upcoming(
        &self,
        query: UpcomingMeetupsQuery,
    ) -> Result<Vec<MeetupSummary>, MeetupReadError> {
        *self.query.lock().unwrap() = Some(query);
        Ok(std::mem::take(&mut *self.items.lock().unwrap()))
    }

    async fn find_detail(&self, id: Uuid) -> Result<Option<MeetupDetail>, MeetupReadError> {
        assert_eq!(id, Uuid::nil());
        Ok(None)
    }
}

#[tokio::test]
async fn berlin_day_windows_use_both_local_midnights() {
    for (now, date, start, end) in [
        (
            "2026-03-28T23:00:00Z",
            "2026-03-29",
            "2026-03-28T23:00:00Z",
            "2026-03-29T22:00:00Z",
        ),
        (
            "2026-10-24T22:00:00Z",
            "2026-10-25",
            "2026-10-24T22:00:00Z",
            "2026-10-25T23:00:00Z",
        ),
        (
            "2026-12-01T22:59:59Z",
            "2026-12-01",
            "2026-11-30T23:00:00Z",
            "2026-12-01T23:00:00Z",
        ),
    ] {
        let app = PublicMeetups::new(Repository::default(), FixedClock(now));
        let page = app
            .list_meetups(MeetupFilters {
                today: true,
                date: Some(date.into()),
                ..Default::default()
            })
            .await
            .unwrap();
        assert!(page.items.is_empty() && page.next.is_none());
        let query = app.repository.query.lock().unwrap().take().unwrap();
        assert_eq!(query.now, now.parse::<DateTime<Utc>>().unwrap());
        assert_eq!(query.fetch_limit, 51);
        let day = query.day.unwrap();
        assert_eq!(day.start, start.parse::<DateTime<Utc>>().unwrap());
        assert_eq!(day.end, end.parse::<DateTime<Utc>>().unwrap());
    }
}

#[tokio::test]
async fn invalid_filters_do_not_query_the_repository() {
    let app = PublicMeetups::new(Repository::default(), FixedClock("2026-10-24T22:00:00Z"));
    for (filters, field) in [
        (
            MeetupFilters {
                kind: Some("Sport".into()),
                ..Default::default()
            },
            "/type",
        ),
        (
            MeetupFilters {
                category: Some("Schwimmen".into()),
                ..Default::default()
            },
            "/category",
        ),
        (
            MeetupFilters {
                district: Some("Mannheim".into()),
                ..Default::default()
            },
            "/district",
        ),
        (
            MeetupFilters {
                limit: Some(0),
                ..Default::default()
            },
            "/limit",
        ),
        (
            MeetupFilters {
                limit: Some(101),
                ..Default::default()
            },
            "/limit",
        ),
        (
            MeetupFilters {
                date: Some("2100-02-29".into()),
                ..Default::default()
            },
            "/date",
        ),
        (
            MeetupFilters {
                date: Some("0000-03-01".into()),
                ..Default::default()
            },
            "/date",
        ),
        (
            MeetupFilters {
                date: Some("2026-3-01".into()),
                ..Default::default()
            },
            "/date",
        ),
        (
            MeetupFilters {
                date: Some("2026-10-24".into()),
                today: true,
                ..Default::default()
            },
            "/date",
        ),
    ] {
        assert_eq!(
            app.list_meetups(filters).await.err(),
            Some(MeetupReadError::Invalid(field))
        );
    }
    assert!(app.repository.query.lock().unwrap().is_none());
    assert!(app.get_meetup(Uuid::nil()).await.unwrap().is_none());
}

#[tokio::test]
async fn page_uses_last_emitted_key_and_actual_participations() {
    let app = PublicMeetups::new(Repository::default(), FixedClock("2026-10-24T22:00:00Z"));
    let key = |number| MeetupKey {
        starts_at: "2026-10-25T01:30:00Z".parse().unwrap(),
        id: Uuid::from_u128(number),
    };
    let item = |number, participant_count| MeetupSummary {
        key: key(number),
        kind: "sport".into(),
        category: "Laufbahnen".into(),
        title: "Test".into(),
        place: MeetupPlace {
            id: "test".into(),
            name: "Test".into(),
            district: "Rheinau".into(),
        },
        ends_at: None,
        max_participants: 50,
        participant_count,
    };
    *app.repository.items.lock().unwrap() = vec![item(1, 1), item(2, 50), item(3, 10)];
    let filters = MeetupFilters {
        kind: Some("sport".into()),
        category: Some("Laufbahnen".into()),
        district: Some("Rheinau".into()),
        after: Some(key(0)),
        limit: Some(2),
        ..Default::default()
    };
    let page = app.list_meetups(filters).await.unwrap();
    assert_eq!(page.next, Some(key(2)));
    assert_eq!(
        page.items
            .iter()
            .map(MeetupSummary::available_places)
            .collect::<Vec<_>>(),
        [49, 0]
    );
    let query = app.repository.query.lock().unwrap().take().unwrap();
    assert_eq!(query.kind.as_deref(), Some("sport"));
    assert_eq!(query.category.as_deref(), Some("Laufbahnen"));
    assert_eq!(query.district.as_deref(), Some("Rheinau"));
    assert_eq!(query.after, Some(key(0)));
    assert!(query.day.is_none());
    assert_eq!(query.fetch_limit, 3);
}

#[tokio::test]
async fn creation_reaches_writer_only_with_valid_input_and_same_actor() {
    use crate::domain::{
        accounts::UserId,
        meetups::creation::{CreationFieldError, NewMeetup},
        sessions::BearerDigest,
    };

    struct Writer;
    impl MeetupWriter for Writer {
        async fn insert_meetup(
            &self,
            actor: Authenticated,
            meetup: NewMeetup,
        ) -> Result<MeetupDetail, MeetupCreationError> {
            assert_eq!(actor.user_id().as_uuid(), Uuid::from_u128(42));
            assert_eq!(actor.session_id(), Uuid::from_u128(27));
            assert_eq!(meetup.title, "Training");
            Err(MeetupCreationError::Unavailable)
        }
    }

    let actor = || {
        Authenticated::new(
            UserId::from_uuid(Uuid::from_u128(42)),
            Uuid::from_u128(27),
            BearerDigest([1; 32]),
        )
    };
    let input = |capacity| MeetupCreationInput {
        kind: "sport".into(),
        category: "Basketballplätze".into(),
        title: " Training ".into(),
        description: None,
        place_id: "probe".into(),
        starts_at: "2026-10-25T00:30:00Z".into(),
        ends_at: None,
        meeting_point: "Eingang".into(),
        max_participants: capacity,
        level: None,
        topic: None,
    };
    let create = CreateMeetups::new(Writer);
    assert_eq!(
        create.create_meetup(actor(), input(1)).await.err(),
        Some(MeetupCreationError::Invalid(CreationFieldError::Range(
            "/maxParticipants"
        )))
    );
    assert_eq!(
        create.create_meetup(actor(), input(2)).await.err(),
        Some(MeetupCreationError::Unavailable)
    );
}
