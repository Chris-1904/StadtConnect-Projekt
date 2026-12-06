use super::*;

fn domains() -> UniversityDomains {
    UniversityDomains::parse("stud.th-mannheim.de, STUD.HS-MANNHEIM.DE ").unwrap()
}

fn time(input: &str) -> DateTime<Utc> {
    input.parse().unwrap()
}

#[test]
fn accepts_both_exact_domains_normalizes_and_preserves_aliases() {
    for domain in UNIVERSITY_DOMAINS {
        let input = format!("\u{2003} FIRST.Last+FoO@{} \t", domain.to_uppercase());
        let email = UniversityEmail::parse(&input, &domains()).ok().unwrap();
        assert_eq!(email.as_str(), format!("first.last+foo@{domain}"));
    }
    assert!(
        UniversityEmail::parse(
            "foo@stud.hs-mannheim.de",
            &UniversityDomains::parse("stud.th-mannheim.de").unwrap()
        )
        .is_err()
    );
    let email = UniversityEmail::parse("!#$%&'*+-/=?^_`{|}~@stud.th-mannheim.de", &domains());
    assert!(email.is_ok());
}

#[test]
fn rejects_empty_or_unapproved_configuration() {
    for input in [
        "",
        " ",
        "https://stud.th-mannheim.de",
        "*.stud.th-mannheim.de",
        "stud.th-mannheim.de.",
        "evil.example",
        "stud.th-mannheim.de,",
        "stud.th-mannheim.de,STUD.TH-MANNHEIM.DE",
    ] {
        assert!(UniversityDomains::parse(input).is_none());
    }
}

#[test]
fn rejects_other_domains_and_invalid_ascii_mailboxes() {
    for domain in [
        "example.invalid",
        "x.stud.th-mannheim.de",
        "stud.hs-mannheim.de.example",
        "stud.hs-mannheirn.de",
        "stud-th-mannheim.de",
    ] {
        let input = format!("foo@{domain}");
        assert_eq!(
            UniversityEmail::parse(&input, &domains()).err(),
            Some(FieldError::EmailDomain)
        );
    }
    for input in [
        "no-at",
        "@stud.th-mannheim.de",
        "foo..bar@stud.th-mannheim.de",
        ".foo@stud.th-mannheim.de",
        "foo.@stud.th-mannheim.de",
        "foo bar@stud.th-mannheim.de",
        "Foo <foo@stud.th-mannheim.de>",
        "foo(comment)@stud.th-mannheim.de",
        "foo@std@stud.th-mannheim.de",
        "foo@stud.th-mannheim.de.",
        "foo@stud.th-mannheіm.de",
        "foo@-example.de",
        "foo@example-.de",
        "foo@[127.0.0.1]",
        "\"foo\"@stud.th-mannheim.de",
    ] {
        assert_eq!(
            UniversityEmail::parse(input, &domains()).err(),
            Some(FieldError::EmailFormat)
        );
    }
    for size in [64, 65, 255] {
        let input = format!("{}@stud.th-mannheim.de", "a".repeat(size));
        assert_eq!(
            UniversityEmail::parse(&input, &domains()).is_ok(),
            size == 64
        );
    }
    let input = format!("x@{}.de", "a".repeat(64));
    assert_eq!(
        UniversityEmail::parse(&input, &domains()).err(),
        Some(FieldError::EmailFormat)
    );
}

#[test]
fn age_uses_the_berlin_midnight_boundary_in_both_time_offsets() {
    for (birth, before, at) in [
        (
            "2008-07-14",
            "2026-07-13T21:59:59.999999Z",
            "2026-07-13T22:00:00Z",
        ),
        (
            "2008-01-14",
            "2026-01-13T22:59:59.999999Z",
            "2026-01-13T23:00:00Z",
        ),
        (
            "2008-02-29",
            "2026-02-28T22:59:59.999999Z",
            "2026-02-28T23:00:00Z",
        ),
    ] {
        assert_eq!(
            BirthDate::parse(birth, time(before)).err(),
            Some(FieldError::MinimumAge)
        );
        let result = BirthDate::parse(birth, time(at)).ok().unwrap();
        assert_eq!(result.as_date().to_string(), birth);
    }
}

#[test]
fn rejects_invalid_calendar_dates_and_future_birth_dates() {
    let now = time("2026-06-01T22:30:00Z");
    for invalid in [
        "0000-01-01",
        "1900-02-29",
        "2100-02-29",
        "2008-2-29",
        "2008/02/29",
        "2000-02-30",
        "2000-02-29Z",
        " 2000-02-29",
        "2000-13-01",
        "２０２６-０１-０１",
    ] {
        assert_eq!(
            BirthDate::parse(invalid, now).err(),
            Some(FieldError::BirthDateFormat)
        );
    }
    assert!(BirthDate::parse("2000-02-29", now).is_ok());
    assert_eq!(
        BirthDate::parse("2026-06-02", now).err(),
        Some(FieldError::MinimumAge)
    );
    assert_eq!(
        BirthDate::parse("2026-06-03", now).err(),
        Some(FieldError::BirthDateInFuture)
    );
}

#[test]
fn text_and_password_lengths_use_unicode_scalars() {
    assert_eq!(
        DisplayName::parse("  Test 🐈  ").ok().unwrap().as_str(),
        "Test 🐈"
    );
    assert!(DisplayName::parse(&"🗺".repeat(80)).is_ok());
    assert_eq!(
        DisplayName::parse("  ").err(),
        Some(FieldError::DisplayNameLength)
    );
    assert_eq!(
        DisplayName::parse(&"a".repeat(81)).err(),
        Some(FieldError::DisplayNameLength)
    );
    assert_eq!(
        DisplayName::parse("Test\u{0000}Name").err(),
        Some(FieldError::DisplayNameFormat)
    );
    for size in [14, 15, 128, 129] {
        let input = "🌻".repeat(size);
        let password = Password::validate(Zeroizing::new(input.clone()));
        if size == 15 || size == 128 {
            assert_eq!(password.ok().unwrap().as_bytes(), input.as_bytes());
        } else {
            assert_eq!(password.err(), Some(FieldError::PasswordLength));
        }
    }
    for input in [
        "abcdefghijklmno",
        "  e\u{301}cole passwort \t",
        "               ",
    ] {
        let password = Password::validate(Zeroizing::new(input.into()))
            .ok()
            .unwrap();
        assert_eq!(password.as_bytes(), input.as_bytes());
    }
}
