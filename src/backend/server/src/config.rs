use std::{
    env::{self, VarError},
    io,
    net::{IpAddr, SocketAddr},
    num::NonZeroU16,
};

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
}
