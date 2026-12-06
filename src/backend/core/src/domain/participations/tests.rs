use super::{ParticipationChange::*, ParticipationConflict::*, ParticipationStatus::*, *};

#[test]
fn participation_rules_preserve_conflict_priority_and_boundary() {
    let now = DateTime::from_timestamp(1_800_000_000, 0).unwrap();
    let future = now + chrono::TimeDelta::microseconds(1);
    let joined = Some(now);
    let snapshot = |starts_at, status, participant_count| ParticipationSnapshot {
        starts_at,
        status,
        participant_count,
        capacity: 2,
    };
    let host = ParticipationStatus::from_membership(true, joined);
    let member = ParticipationStatus::from_membership(false, joined);
    let absent = ParticipationStatus::from_membership(false, Option::None);
    assert_eq!((host, member, absent), (Host(now), Confirmed(now), None));

    for (change, status, count, expected) in [
        (Join, absent, 1, Ok(())),
        (Join, absent, 2, Err(Full)),
        (Join, member, 1, Err(AlreadyJoined)),
        (Join, member, 2, Err(AlreadyJoined)),
        (Join, host, 1, Err(AlreadyJoined)),
        (Withdraw, host, 2, Err(HostWithdrawal)),
        (Withdraw, member, 2, Ok(())),
        (Withdraw, absent, 2, Ok(())),
    ] {
        assert_eq!(snapshot(future, status, count).check(change, now), expected);
        assert_eq!(
            snapshot(now, status, count).check(change, now),
            Err(Started)
        );
    }
}
