use std::{
    env::{self, VarError},
    io,
    net::{IpAddr, SocketAddr},
    num::NonZeroU16,
};

use stadtconnect_adapters::{
    http::{CookieProfile, RegistrationHttpConfig},
    postgres::{RegistrationLimits, SessionLimits},
};
use stadtconnect_core::domain::accounts::{UNIVERSITY_DOMAINS, UniversityDomains};
use url::{Host, Url};
use zeroize::Zeroizing;

const HOST_ENV: &str = "STADTCONNECT_HOST";
const PORT_ENV: &str = "STADTCONNECT_PORT";
const DATABASE_ENV: &str = "DATABASE_URL";

pub(crate) struct Config {
    pub(crate) listen_address: SocketAddr,
    pub(crate) database_url: String,
}

impl Config {
    pub(crate) fn from_env() -> io::Result<Self> {
        let host = read_env(HOST_ENV)?;
        let port = read_env(PORT_ENV)?;
        Self::from_values(host.as_deref(), port.as_deref(), read_env(DATABASE_ENV)?)
    }

    fn from_values(
        host: Option<&str>,
        port: Option<&str>,
        database_url: Option<String>,
    ) -> io::Result<Self> {
        let host = host.unwrap_or("127.0.0.1").parse::<IpAddr>().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{HOST_ENV} muss eine IPv4- oder IPv6-Adresse sein"),
            )
        })?;
        let port = port.unwrap_or("8080").parse::<NonZeroU16>().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{PORT_ENV} muss eine Portnummer von 1 bis 65535 sein"),
            )
        })?;

        let database_url = database_url
            .filter(|url| !url.trim().is_empty())
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("{DATABASE_ENV} muss gesetzt sein"),
                )
            })?;
        if !database_url.starts_with("postgres://") && !database_url.starts_with("postgresql://") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{DATABASE_ENV} muss eine PostgreSQL-Verbindungs-URL sein"),
            ));
        }

        Ok(Self {
            listen_address: SocketAddr::new(host, port.get()),
            database_url,
        })
    }
}

pub(crate) struct AuthConfig {
    pub(crate) http: RegistrationHttpConfig,
    pub(crate) domains: UniversityDomains,
    pub(crate) rate_key: [u8; 32],
    pub(crate) limits: RegistrationLimits,
    pub(crate) session_limits: SessionLimits,
    pub(crate) cookies: CookieProfile,
    pub(crate) host: String,
}

impl AuthConfig {
    pub(crate) fn from_env(listen_address: SocketAddr) -> io::Result<Self> {
        if read_env("STADTCONNECT_AUTH_MODE")?.as_deref() != Some("closed-development") {
            return Err(invalid(
                "STADTCONNECT_AUTH_MODE muss closed-development sein",
            ));
        }
        let origin = required_env("STADTCONNECT_ORIGIN")?;
        validate_origin(&origin)?;
        let (scheme, host) = origin.split_once("://").expect("validierte Origin");
        let profile = read_env("STADTCONNECT_COOKIE_PROFILE")?;
        let cookies = cookie_profile(scheme, profile.as_deref())?;
        let host = host.to_owned();
        let domains = read_env("STADTCONNECT_UNIVERSITY_DOMAINS")?
            .unwrap_or_else(|| UNIVERSITY_DOMAINS.join(","));
        let domains = UniversityDomains::parse(&domains).ok_or_else(|| {
            invalid("STADTCONNECT_UNIVERSITY_DOMAINS enthält eine ungültige Freigabeliste")
        })?;
        let limit_key = Zeroizing::new(required_env("STADTCONNECT_RATE_LIMIT_KEY")?);
        let rate_key = hex_key(&limit_key, "STADTCONNECT_RATE_LIMIT_KEY")?;
        let proxy_key = read_env("STADTCONNECT_PROXY_KEY")?.map(Zeroizing::new);
        if proxy_key.is_none() && !listen_address.ip().to_canonical().is_loopback() {
            return Err(invalid(
                "Ein Nicht-Loopback-Listener erfordert STADTCONNECT_PROXY_KEY",
            ));
        }
        if let Some(key) = &proxy_key
            && hex_key(key, "STADTCONNECT_PROXY_KEY")? == rate_key
        {
            return Err(invalid(
                "Proxy- und Rate-Limit-Schlüssel müssen verschieden sein",
            ));
        }
        Ok(Self {
            http: RegistrationHttpConfig::new(origin, proxy_key),
            domains,
            rate_key,
            cookies,
            host,
            session_limits: session_limits()?,
            limits: RegistrationLimits {
                clients_per_hour: limit("STADTCONNECT_REGISTER_CLIENTS_PER_HOUR", 5)?,
                emails_per_hour: limit("STADTCONNECT_REGISTER_EMAILS_PER_HOUR", 3)?,
                global_per_minute: limit("STADTCONNECT_REGISTER_GLOBAL_PER_MINUTE", 30)?,
            },
        })
    }
}

fn cookie_profile(scheme: &str, profile: Option<&str>) -> io::Result<CookieProfile> {
    match (scheme, profile) {
        ("http", Some("loopback-http")) => Ok(CookieProfile::LoopbackHttp),
        ("https", None | Some("https")) => Ok(CookieProfile::Https),
        _ => Err(invalid(
            "STADTCONNECT_COOKIE_PROFILE und STADTCONNECT_ORIGIN passen nicht zusammen",
        )),
    }
}

fn session_limits() -> io::Result<SessionLimits> {
    let defaults = SessionLimits::default();
    Ok(SessionLimits {
        login_global_per_minute: limit(
            "STADTCONNECT_LOGIN_GLOBAL_PER_MINUTE",
            defaults.login_global_per_minute,
        )?,
        login_clients_per_15_minutes: limit(
            "STADTCONNECT_LOGIN_CLIENTS_PER_15_MINUTES",
            defaults.login_clients_per_15_minutes,
        )?,
        login_emails_per_15_minutes: limit(
            "STADTCONNECT_LOGIN_EMAILS_PER_15_MINUTES",
            defaults.login_emails_per_15_minutes,
        )?,
        restore_global_per_minute: limit(
            "STADTCONNECT_RESTORE_GLOBAL_PER_MINUTE",
            defaults.restore_global_per_minute,
        )?,
        restore_clients_per_minute: limit(
            "STADTCONNECT_RESTORE_CLIENTS_PER_MINUTE",
            defaults.restore_clients_per_minute,
        )?,
        restore_sessions_per_minute: limit(
            "STADTCONNECT_RESTORE_SESSIONS_PER_MINUTE",
            defaults.restore_sessions_per_minute,
        )?,
    })
}

fn validate_origin(origin: &str) -> io::Result<()> {
    let url = Url::parse(origin).map_err(|_| invalid_origin())?;
    let loopback = match url.host() {
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        Some(Host::Domain(host)) => host == "localhost",
        None => false,
    };
    if !matches!(url.scheme(), "http" | "https")
        || !loopback
        || url.port_or_known_default() == Some(0)
        || url.origin().ascii_serialization() != origin
    {
        return Err(invalid_origin());
    }
    Ok(())
}

fn invalid_origin() -> io::Error {
    invalid("STADTCONNECT_ORIGIN muss eine kanonische HTTP(S)-Loopback-Origin sein")
}

fn hex_key(value: &str, name: &str) -> io::Result<[u8; 32]> {
    let mut key = [0; 32];
    hex::decode_to_slice(value, &mut key)
        .map_err(|_| invalid(&format!("{name} muss aus 64 Hex-Zeichen bestehen")))?;
    Ok(key)
}

fn limit(name: &str, default: i32) -> io::Result<i32> {
    match read_env(name)? {
        None => Ok(default),
        Some(value) => parse_limit(&value, name),
    }
}

fn parse_limit(value: &str, name: &str) -> io::Result<i32> {
    value
        .parse()
        .ok()
        .filter(|value| (1..=10_000).contains(value))
        .ok_or_else(|| invalid(&format!("{name} muss zwischen 1 und 10000 liegen")))
}

pub(crate) fn required_env(name: &str) -> io::Result<String> {
    read_env(name)?
        .filter(|value| !value.trim().is_empty())
        .ok_or_else(|| invalid(&format!("{name} muss gesetzt sein")))
}

pub(crate) fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn read_env(name: &str) -> io::Result<Option<String>> {
    match env::var(name) {
        Ok(value) => Ok(Some(value)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("{name} enthält ungültiges Unicode"),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(host: Option<&str>, port: Option<&str>) -> io::Result<Config> {
        Config::from_values(
            host,
            port,
            Some("postgresql://localhost/stadtconnect".into()),
        )
    }

    #[test]
    fn defaults_to_ipv4_loopback_and_port_8080() {
        let config = config(None, None).unwrap();
        assert_eq!(config.listen_address, ([127, 0, 0, 1], 8080).into());
    }

    #[test]
    fn accepts_ipv6_and_a_custom_port() {
        let config = config(Some("::1"), Some("9090")).unwrap();
        assert_eq!(config.listen_address, "[::1]:9090".parse().unwrap());
    }

    #[test]
    fn rejects_invalid_hosts() {
        for host in ["", "localhost", "127.0.0.1:8080", "[::1]"] {
            let error = config(Some(host), None).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(error.to_string().contains(HOST_ENV));
        }
    }

    #[test]
    fn rejects_invalid_ports() {
        for port in ["", "0", "-1", "65536", "abc"] {
            let error = config(None, Some(port)).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(error.to_string().contains(PORT_ENV));
        }
    }

    #[test]
    fn requires_a_postgres_database_url_without_echoing_its_value() {
        for value in [None, Some("  "), Some("mysql://user:example@localhost/db")] {
            let error = Config::from_values(None, None, value.map(String::from))
                .err()
                .unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(error.to_string().contains(DATABASE_ENV));
            assert!(!error.to_string().contains("example"));
        }
    }
    #[test]
    fn only_accepts_canonical_loopback_origins() {
        for origin in [
            "http://127.0.0.1:8000",
            "http://localhost",
            "https://[::1]:9443",
        ] {
            assert!(validate_origin(origin).is_ok());
        }
        for origin in [
            "http://127.0.0.1:0",
            "http://127.0.0.1:80",
            "http://127.0.0.1:8000/",
            "http://127.0.0.1:8000?private",
            "http://outside.test",
            "file://localhost",
            "http://localhost.example",
            "http://person:secret@localhost",
            "null",
        ] {
            let error = validate_origin(origin).unwrap_err();
            assert!(error.to_string().contains("STADTCONNECT_ORIGIN"));
            assert!(!error.to_string().contains(origin));
        }
    }

    #[test]
    fn only_allows_the_explicit_http_profile_on_a_validated_loopback_origin() {
        assert!(matches!(
            cookie_profile("http", Some("loopback-http")),
            Ok(CookieProfile::LoopbackHttp)
        ));
        assert!(matches!(
            cookie_profile("https", None),
            Ok(CookieProfile::Https)
        ));
        assert!(matches!(
            cookie_profile("https", Some("https")),
            Ok(CookieProfile::Https)
        ));
        for (scheme, profile) in [
            ("http", None),
            ("http", Some("https")),
            ("https", Some("loopback-http")),
        ] {
            assert!(cookie_profile(scheme, profile).is_err());
        }
        assert!(validate_origin("https://public.invalid").is_err());
    }

    #[test]
    fn validates_limits_and_key_format_without_echoing_values() {
        assert_eq!(parse_limit("5", "TEST_LIMIT").unwrap(), 5);
        for value in ["0", "-1", "10001", "synthetic-invalid"] {
            assert!(parse_limit(value, "TEST_LIMIT").is_err());
        }
        assert_eq!(hex_key(&"a1".repeat(32), "TEST_KEY").unwrap(), [0xa1; 32]);
        let error = hex_key("synthetic-secret-marker", "TEST_KEY").unwrap_err();
        assert!(error.to_string().contains("TEST_KEY"));
        assert!(!error.to_string().contains("synthetic-secret-marker"));
    }
}
