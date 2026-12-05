use std::{
    env::{self, VarError},
    io,
    net::{IpAddr, SocketAddr},
    num::NonZeroU16,
};

const HOST_ENV: &str = "STADTCONNECT_HOST";
const PORT_ENV: &str = "STADTCONNECT_PORT";

pub(crate) struct Config {
    pub(crate) listen_address: SocketAddr,
}

impl Config {
    pub(crate) fn from_env() -> io::Result<Self> {
        let host = read_env(HOST_ENV)?;
        let port = read_env(PORT_ENV)?;
        Self::from_values(host.as_deref(), port.as_deref())
    }

    fn from_values(host: Option<&str>, port: Option<&str>) -> io::Result<Self> {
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

        Ok(Self {
            listen_address: SocketAddr::new(host, port.get()),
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

    #[test]
    fn defaults_to_ipv4_loopback_and_port_8080() {
        let config = Config::from_values(None, None).unwrap();
        assert_eq!(config.listen_address, ([127, 0, 0, 1], 8080).into());
    }

    #[test]
    fn accepts_ipv6_and_a_custom_port() {
        let config = Config::from_values(Some("::1"), Some("9090")).unwrap();
        assert_eq!(config.listen_address, "[::1]:9090".parse().unwrap());
    }

    #[test]
    fn rejects_invalid_hosts() {
        for host in ["", "localhost", "127.0.0.1:8080", "[::1]"] {
            let error = Config::from_values(Some(host), None).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(error.to_string().contains(HOST_ENV));
        }
    }

    #[test]
    fn rejects_invalid_ports() {
        for port in ["", "0", "-1", "65536", "abc"] {
            let error = Config::from_values(None, Some(port)).err().unwrap();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
            assert!(error.to_string().contains(PORT_ENV));
        }
    }
}
