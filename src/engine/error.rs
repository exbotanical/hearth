use std::error::Error as _;
use std::io;
use std::net::SocketAddr;
use std::path::PathBuf;

/// Every failure a command reports, and every reason a unit file is invalid.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("HOME is unset or empty")]
    NoHome,

    #[error("HOME is not valid UTF-8")]
    NonUtf8Home,

    #[error("reading {path}")]
    Read { path: PathBuf, source: io::Error },

    #[error("writing {path}")]
    Write { path: PathBuf, source: io::Error },

    #[error("parsing the configuration {path}")]
    ConfigParse {
        path: PathBuf,
        source: toml::de::Error,
    },

    #[error(
        "refusing to listen on {addr}, which is not a loopback address: the dashboard has no authentication"
    )]
    NonLoopbackListen { addr: SocketAddr },

    #[error("invalid glob pattern {pattern}")]
    InvalidGlob {
        pattern: String,
        source: glob::PatternError,
    },

    #[error("line {line} is neither a section, an assignment, nor a comment")]
    Syntax { line: usize },

    #[error("the id {id} does not match ^[a-z0-9][a-z0-9-]*$")]
    InvalidId { id: String },

    #[error("the id {id} is a reserved route")]
    ReservedId { id: String },

    #[error("{key}={value} is neither yes nor no")]
    InvalidBoolean { key: &'static str, value: String },

    #[error("Health={value} does not start with /")]
    InvalidHealth { value: String },

    #[error("Web=yes and Health= need a PORT= in [Service] Environment=")]
    MissingPort,

    #[error("PORT={value} is not a port number from 1 to 65535")]
    InvalidPort { value: String },

    #[error("another unit has the id {id}")]
    DuplicateId { id: String },

    #[error("{path} has no [X-Hearth] section")]
    NoHearthSection { path: PathBuf },

    #[error("the systemd user manager has no unit {name}")]
    NoSuchUnit { name: String },

    #[error("calling the systemd user manager over D-Bus")]
    Dbus(#[source] zbus::Error),

    #[error("listening on {addr}")]
    Bind { addr: SocketAddr, source: io::Error },

    #[error("serving HTTP")]
    Serve(#[source] io::Error),

    #[error("installing the handlers of SIGTERM and SIGINT")]
    Signal(#[source] io::Error),

    #[error("a blocking task failed: {0}")]
    Task(String),

    #[error("[X-Hearth] has no key {key}")]
    UnknownKey { key: String },

    #[error("serializing JSON")]
    Json(#[source] serde_json::Error),

    #[error("writing to standard output")]
    Stdout(#[source] io::Error),
}

impl Error {
    /// Joins the error and each of its sources with `: `.
    pub fn report(&self) -> String {
        let mut message = self.to_string();
        let mut source = self.source();
        while let Some(cause) = source {
            message.push_str(": ");
            message.push_str(&cause.to_string());
            source = cause.source();
        }
        message
    }
}
