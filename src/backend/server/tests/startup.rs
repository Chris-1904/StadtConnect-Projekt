use std::{
    net::TcpListener,
    process::{Command, Output},
};

use serde_json::Value;

fn start_server(database_url: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_stadtconnect-server"));
    command
        .env_remove("DATABASE_URL")
        .env_remove("STADTCONNECT_HOST")
        .env_remove("STADTCONNECT_PORT")
        .env_remove("STADTCONNECT_PROXY_KEY")
        .env("STADTCONNECT_AUTH_MODE", "closed-development")
        .env("STADTCONNECT_COOKIE_PROFILE", "loopback-http")
        .env("STADTCONNECT_RATE_LIMIT_KEY", "00".repeat(32))
        .env("STADTCONNECT_ORIGIN", "http://127.0.0.1:8000");
    if let Some(url) = database_url {
        command.env("DATABASE_URL", url);
    }
    command.output().unwrap()
}

fn assert_startup_error(output: &Output, expected_message: &str) {
    let mut lines = output.stderr.split(|byte| *byte == b'\n');
    let event: Value = serde_json::from_slice(lines.next().unwrap()).unwrap();
    assert!(lines.all(|line| line.is_empty()));
    assert!(event["timestamp"].is_string());
    assert_eq!(event["level"], "ERROR");
    assert_eq!(event["fields"]["error"], expected_message);
}

#[test]
fn refuses_to_start_without_database_configuration() {
    let output = start_server(None);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("DATABASE_URL muss gesetzt sein"));
    assert_startup_error(&output, "DATABASE_URL muss gesetzt sein");
}

#[test]
fn refuses_to_start_when_database_does_not_respond() {
    // Dieser lokale Test-Socket nimmt keine PostgreSQL-Verbindungen an.
    let unresponsive = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!(
        "postgres://stadtconnect_app:phase02-test-only@{}/test",
        unresponsive.local_addr().unwrap()
    );
    let output = start_server(Some(&url));
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("Verbindung zu PostgreSQL konnte nicht hergestellt werden"));
    assert!(!error.contains("phase02-test-only"));
    assert!(!error.contains("postgres://"));
    assert_startup_error(
        &output,
        "Verbindung zu PostgreSQL konnte nicht hergestellt werden",
    );
}

#[test]
fn invalid_connection_url_does_not_expose_its_components() {
    let output = start_server(Some(
        "postgresql://test-username:test-password@127.0.0.1:invalid/test-database",
    ));
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_startup_error(
        &output,
        "DATABASE_URL ist keine gültige PostgreSQL-Verbindungs-URL",
    );
    let error = String::from_utf8_lossy(&output.stderr);
    for private in [
        "postgresql://",
        "test-username",
        "test-password",
        "test-database",
    ] {
        assert!(!error.contains(private));
    }
}
