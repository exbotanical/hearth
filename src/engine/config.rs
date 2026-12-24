use std::fs;
use std::io;
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;

use serde::Deserialize;

use super::error::Error;
use super::paths::Dirs;

const DEFAULT_PORT: u16 = 8340;
const DEFAULT_HOST: &str = "hearth";
const DEFAULT_UNITS: [&str; 2] = [
    "~/.config/systemd/user/*.service",
    "~/.config/systemd/user/*.timer",
];

/// The configuration of a run, with every unit pattern expanded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// A loopback address, because the dashboard starts and stops services without
    /// authentication.
    pub listen: SocketAddr,
    /// The host name that a proxy on port 80 serves the dashboard at.
    pub host: String,
    pub units: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    listen: Option<SocketAddr>,
    host: Option<String>,
    units: Option<Vec<String>>,
}

impl Config {
    /// Loads the file at `explicit`, which must exist, or else `hearth/config.toml` in the
    /// configuration directory, whose absence means the defaults.
    pub fn load(explicit: Option<&Path>, dirs: &Dirs) -> Result<Self, Error> {
        let path =
            explicit.map_or_else(|| dirs.config.join("hearth/config.toml"), Path::to_path_buf);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound && explicit.is_none() => {
                String::new()
            }
            Err(source) => return Err(Error::Read { path, source }),
        };
        let raw = toml::from_str(&text).map_err(|source| Error::ConfigParse { path, source })?;
        resolve(raw, dirs)
    }
}

fn resolve(raw: RawConfig, dirs: &Dirs) -> Result<Config, Error> {
    let listen = raw
        .listen
        .unwrap_or(SocketAddr::from((Ipv4Addr::LOCALHOST, DEFAULT_PORT)));
    if !listen.ip().is_loopback() {
        return Err(Error::NonLoopbackListen { addr: listen });
    }
    let units = raw
        .units
        .unwrap_or_else(|| DEFAULT_UNITS.map(String::from).to_vec());
    Ok(Config {
        listen,
        host: raw.host.unwrap_or_else(|| DEFAULT_HOST.to_owned()),
        units: units.iter().map(|pattern| dirs.expand(pattern)).collect(),
    })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn dirs(config: PathBuf) -> Dirs {
        Dirs {
            home: "/home/u".into(),
            config,
        }
    }

    fn parse(text: &str) -> Result<Config, Error> {
        let raw = toml::from_str(text).map_err(|source| Error::ConfigParse {
            path: PathBuf::new(),
            source,
        })?;
        resolve(raw, &dirs(PathBuf::from("/home/u/.config")))
    }

    #[test]
    fn an_empty_configuration_has_the_defaults() {
        assert_eq!(
            parse("").unwrap(),
            Config {
                listen: "127.0.0.1:8340".parse().unwrap(),
                host: "hearth".into(),
                units: vec![
                    "/home/u/.config/systemd/user/*.service".into(),
                    "/home/u/.config/systemd/user/*.timer".into(),
                ],
            }
        );
    }

    #[test]
    fn every_key_replaces_its_default() {
        let config = parse(
            r#"
            listen = "[::1]:9000"
            host = "dash"
            units = ["~/units/*.service", "/etc/x/*.timer"]
            "#,
        )
        .unwrap();
        assert_eq!(
            config,
            Config {
                listen: "[::1]:9000".parse().unwrap(),
                host: "dash".into(),
                units: vec!["/home/u/units/*.service".into(), "/etc/x/*.timer".into()],
            }
        );
    }

    #[test]
    fn a_non_loopback_listen_address_is_an_error() {
        for listen in ["0.0.0.0:8340", "[::]:8340", "192.168.0.2:80"] {
            assert!(
                matches!(
                    parse(&format!("listen = \"{listen}\"")),
                    Err(Error::NonLoopbackListen { .. })
                ),
                "{listen}"
            );
        }
    }

    #[test]
    fn unknown_keys_and_invalid_values_are_parse_errors() {
        for text in [
            "port = 1",
            "listen = \"localhost:80\"",
            "listen = 8340",
            "units = \"*.service\"",
        ] {
            assert!(
                matches!(parse(text), Err(Error::ConfigParse { .. })),
                "{text}"
            );
        }
    }

    #[test]
    fn load_reads_the_explicit_or_the_default_file() {
        let dir = tempfile::tempdir().unwrap();
        let dirs = dirs(dir.path().join("config"));
        assert_eq!(Config::load(None, &dirs).unwrap().host, "hearth");
        assert!(matches!(
            Config::load(Some(&dir.path().join("missing.toml")), &dirs),
            Err(Error::Read { .. })
        ));

        fs::create_dir_all(dir.path().join("config/hearth")).unwrap();
        fs::write(dir.path().join("config/hearth/config.toml"), "host = \"a\"").unwrap();
        assert_eq!(Config::load(None, &dirs).unwrap().host, "a");

        let explicit = dir.path().join("elsewhere.toml");
        fs::write(&explicit, "host = \"b\"").unwrap();
        assert_eq!(Config::load(Some(&explicit), &dirs).unwrap().host, "b");
    }
}
