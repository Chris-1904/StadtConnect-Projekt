use super::*;

fn sport() -> MeetupCreationInput {
    MeetupCreationInput {
        kind: "sport".into(),
        category: "Basketballplätze".into(),
        title: "\u{2003}🏀 Training ".into(),
        description: Some(" Beschreibung ".into()),
        place_id: "probe".into(),
        starts_at: "2026-10-25T00:30:00Z".into(),
        ends_at: Some("2026-10-25T01:30:00.123456Z".into()),
        meeting_point: " Eingang ".into(),
        max_participants: 2,
        level: None,
        topic: None,
    }
}

fn study() -> MeetupCreationInput {
    MeetupCreationInput {
        kind: "study".into(),
        category: "Bibliotheken".into(),
        max_participants: 50,
        ends_at: None,
        topic: Some(" Analysis ".into()),
        ..sport()
    }
}

#[test]
fn normalizes_text_and_compares_berlin_repeated_hour_as_utc_instants() {
    let sport = NewMeetup::try_from(sport()).unwrap();
    assert_eq!(sport.title, "🏀 Training");
    assert_eq!(sport.description.as_deref(), Some("Beschreibung"));
    assert_eq!(sport.meeting_point, "Eingang");
    assert_eq!(sport.level.as_deref(), Some("all"));
    assert!(sport.topic.is_none());
    assert_eq!(
        (sport.ends_at.unwrap() - sport.starts_at).num_microseconds(),
        Some(3_600_123_456)
    );
    assert_eq!(sport.max_participants, 2);

    let study = NewMeetup::try_from(study()).unwrap();
    assert_eq!(study.topic.as_deref(), Some("Analysis"));
    assert!(study.level.is_none());
    assert!(study.ends_at.is_none());
    assert_eq!(study.max_participants, 50);
}

#[test]
fn rejects_incompatible_meetup_fields_and_ranges() {
    use CreationFieldError::*;
    let cases: [(MeetupCreationInput, CreationFieldError); 14] = [
        (
            MeetupCreationInput {
                kind: "other".into(),
                ..sport()
            },
            Format("/kind"),
        ),
        (
            MeetupCreationInput {
                category: "other".into(),
                ..sport()
            },
            Format("/category"),
        ),
        (
            MeetupCreationInput {
                category: "Bibliotheken".into(),
                ..sport()
            },
            CategoryMismatch,
        ),
        (
            MeetupCreationInput {
                category: "Basketballplätze".into(),
                ..study()
            },
            CategoryMismatch,
        ),
        (
            MeetupCreationInput {
                level: Some("all".into()),
                ..study()
            },
            Unexpected("/level"),
        ),
        (
            MeetupCreationInput {
                topic: None,
                ..study()
            },
            Required("/topic"),
        ),
        (
            MeetupCreationInput {
                topic: Some(" ".into()),
                ..sport()
            },
            Unexpected("/topic"),
        ),
        (
            MeetupCreationInput {
                level: Some("expert".into()),
                ..sport()
            },
            Format("/level"),
        ),
        (
            MeetupCreationInput {
                title: "🏀".repeat(91),
                ..sport()
            },
            Range("/title"),
        ),
        (
            MeetupCreationInput {
                meeting_point: " ".into(),
                ..sport()
            },
            Required("/meetingPoint"),
        ),
        (
            MeetupCreationInput {
                description: Some("a".repeat(801)),
                ..sport()
            },
            Range("/description"),
        ),
        (
            MeetupCreationInput {
                place_id: "bad\0id".into(),
                ..sport()
            },
            Format("/placeId"),
        ),
        (
            MeetupCreationInput {
                max_participants: 1,
                ..sport()
            },
            Range("/maxParticipants"),
        ),
        (
            MeetupCreationInput {
                max_participants: 51,
                ..study()
            },
            Range("/maxParticipants"),
        ),
    ];
    for (input, expected) in cases {
        assert_eq!(NewMeetup::try_from(input).unwrap_err(), expected);
    }
}

#[test]
fn checks_catalog_identity_category_and_strict_start_boundary() {
    use CreationFieldError::*;
    let meetup = NewMeetup::try_from(sport()).unwrap();
    assert_eq!(meetup.check_place(None), Err(PlaceNotFound));
    assert_eq!(
        meetup.check_place(Some(&["Bibliotheken".into()])),
        Err(CategoryMismatch)
    );
    assert_eq!(
        meetup.check_place(Some(std::slice::from_ref(&meetup.category))),
        Ok(())
    );
    assert_eq!(meetup.check_start(meetup.starts_at), Err(StartNotInFuture));
    assert_eq!(
        meetup.check_start(meetup.ends_at.unwrap()),
        Err(StartNotInFuture)
    );
    assert_eq!(
        meetup.check_start("2026-10-25T00:29:59.999999Z".parse().unwrap()),
        Ok(())
    );
}

#[test]
fn enforces_calendar_zone_precision_and_end_order() {
    for value in [
        "0000-01-01T04:05:06Z",
        "10000-01-01T04:05:06Z",
        "2100-02-29T04:05:06Z",
        "2026-03-29T02:30:00",
        "2026-10-25T02:30:00+01:00",
        "2026-10-25t02:30:00z",
        "2026-10-25T02:30:00z",
        "2026-10-25T24:00:00Z",
        "2026-10-25T00:30:60Z",
        "2026-10-25T00:30:59.Z",
        "2026-10-25T00:30:59.1234567Z",
        "2026-10-25T00:30Z",
        "2026-10-25T 0:30:00Z",
    ] {
        assert_eq!(
            utc_instant(value, "/startsAt"),
            Err(CreationFieldError::Format("/startsAt")),
            "{value}"
        );
    }
    for value in [
        "0001-01-01T00:00:00Z",
        "2000-02-29T00:00:00.1Z",
        "9999-12-31T23:59:59.999999Z",
    ] {
        assert!(utc_instant(value, "/startsAt").is_ok(), "{value}");
    }
    for end in ["2026-10-25T00:30:00Z", "2026-10-25T00:29:59.999999Z"] {
        let input = MeetupCreationInput {
            ends_at: Some(end.into()),
            ..sport()
        };
        assert_eq!(
            NewMeetup::try_from(input).unwrap_err(),
            CreationFieldError::EndNotAfterStart
        );
    }
}
