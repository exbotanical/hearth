use std::path::PathBuf;

use serde::Serialize;

use super::error::Error;
use super::ini::Document;

/// The section through which a unit opts in. systemd ignores sections whose names start with
/// `X-` (systemd.unit(5)).
pub const SECTION: &str = "X-Hearth";

/// Ids that would shadow a route of the dashboard.
const RESERVED_IDS: [&str; 2] = ["api", "assets"];

/// The keys of the section; any other key is a mistake, such as a misspelled `Enabled=`.
const KEYS: [&str; 5] = ["Id", "Name", "Web", "Health", "Enabled"];

/// The spellings of true and of false that systemd accepts, in any case (`parse_boolean` in
/// systemd's src/basic/parse-util.c).
const TRUE: [&str; 6] = ["1", "yes", "y", "true", "t", "on"];
const FALSE: [&str; 6] = ["0", "no", "n", "false", "f", "off"];

/// A unit file that opts in through a valid `[X-Hearth]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unit {
    pub id: String,
    pub name: String,
    /// The systemd unit name, which is the file name the pattern matched.
    pub systemd_name: String,
    /// The unit file with every symbolic link resolved, which is the file that toggling edits.
    pub path: PathBuf,
    pub web: bool,
    pub port: Option<u16>,
    pub health_path: Option<String>,
    pub enabled: bool,
}

impl Unit {
    /// Reads the unit `unit` from its parsed file at `path`, or returns `None` when the file has
    /// no `[X-Hearth]` section.
    pub fn from_document(
        unit: &str,
        path: PathBuf,
        document: &Document,
    ) -> Option<Result<Self, Error>> {
        document
            .has_section(SECTION)
            .then(|| Self::read(unit, path, document))
    }

    fn read(unit: &str, path: PathBuf, document: &Document) -> Result<Self, Error> {
        if let Some(assignment) = document.assignments.iter().find(|assignment| {
            assignment.section == SECTION && !KEYS.contains(&assignment.key.as_str())
        }) {
            return Err(Error::UnknownKey {
                key: assignment.key.clone(),
            });
        }
        let field = |key| {
            document
                .last(SECTION, key)
                .map(|assignment| assignment.value.as_str())
        };
        let stem = unit.rsplit_once('.').map_or(unit, |(stem, _)| stem);
        let id = field("Id").unwrap_or(stem).to_owned();
        validate_id(&id)?;
        let web = boolean("Web", field("Web"), false)?;
        let enabled = boolean("Enabled", field("Enabled"), true)?;
        let health_path = field("Health").map(health).transpose()?;
        let port = if unit.ends_with(".service") {
            port(document)?
        } else {
            None
        };
        if port.is_none() && (web || health_path.is_some()) {
            return Err(Error::MissingPort);
        }
        let name = field("Name")
            .or_else(|| {
                document
                    .last("Unit", "Description")
                    .map(|assignment| assignment.value.as_str())
            })
            .unwrap_or(&id)
            .to_owned();
        Ok(Self {
            id,
            name,
            systemd_name: unit.to_owned(),
            path,
            web,
            port,
            health_path,
            enabled,
        })
    }
}

fn validate_id(id: &str) -> Result<(), Error> {
    let mut bytes = id.bytes();
    let first_valid = bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit());
    let rest_valid =
        bytes.all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    if !(first_valid && rest_valid) {
        return Err(Error::InvalidId { id: id.to_owned() });
    }
    if RESERVED_IDS.contains(&id) {
        return Err(Error::ReservedId { id: id.to_owned() });
    }
    Ok(())
}

fn boolean(key: &'static str, value: Option<&str>, default: bool) -> Result<bool, Error> {
    match value {
        None => Ok(default),
        Some(value)
            if TRUE
                .iter()
                .any(|spelling| value.eq_ignore_ascii_case(spelling)) =>
        {
            Ok(true)
        }
        Some(value)
            if FALSE
                .iter()
                .any(|spelling| value.eq_ignore_ascii_case(spelling)) =>
        {
            Ok(false)
        }
        Some(value) => Err(Error::InvalidBoolean {
            key,
            value: value.to_owned(),
        }),
    }
}

fn health(value: &str) -> Result<String, Error> {
    if value.starts_with('/') {
        Ok(value.to_owned())
    } else {
        Err(Error::InvalidHealth {
            value: value.to_owned(),
        })
    }
}

/// The last `PORT=` among the `[Service]` `Environment=` assignments, where an empty assignment
/// resets the list, as systemd.exec(5) describes.
fn port(document: &Document) -> Result<Option<u16>, Error> {
    let mut port = None;
    for assignment in document.values("Service", "Environment") {
        if assignment.value.is_empty() {
            port = None;
        }
        for word in words(&assignment.value) {
            if let Some(value) = word.strip_prefix("PORT=") {
                port = Some(value.to_owned());
            }
        }
    }
    port.map(|value| match value.parse::<u16>() {
        Ok(port) if port != 0 => Ok(port),
        _ => Err(Error::InvalidPort { value }),
    })
    .transpose()
}

/// Splits a value into words at unquoted whitespace, removing single and double quotes and the
/// backslash of each escaped character.
fn words(value: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = None::<String>;
    let mut quote = None;
    let mut chars = value.chars();
    while let Some(char) = chars.next() {
        match (char, quote) {
            ('\\', _) => word.get_or_insert_default().extend(chars.next()),
            ('"' | '\'', None) => {
                word.get_or_insert_default();
                quote = Some(char);
            }
            (char, Some(open)) if char == open => quote = None,
            (char, None) if char.is_whitespace() => words.extend(word.take()),
            (char, _) => word.get_or_insert_default().push(char),
        }
    }
    words.extend(word);
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    type Expect = fn(&Error) -> bool;

    fn read(unit: &str, text: &str) -> Option<Result<Unit, Error>> {
        Unit::from_document(unit, "/u".into(), &Document::parse(text).unwrap())
    }

    #[test]
    fn a_file_without_the_section_does_not_opt_in() {
        assert!(read("a.service", "[Unit]\nDescription=A\n").is_none());
    }

    #[test]
    fn unset_keys_take_their_defaults() {
        let unit = read("my-app.service", "[X-Hearth]\n").unwrap().unwrap();
        assert_eq!(
            unit,
            Unit {
                id: "my-app".into(),
                name: "my-app".into(),
                systemd_name: "my-app.service".into(),
                path: "/u".into(),
                web: false,
                port: None,
                health_path: None,
                enabled: true,
            }
        );
    }

    #[test]
    fn every_key_is_read() {
        let text = "[Unit]\nDescription=Ignored\n[X-Hearth]\nId=web-1\nName=Web One\nWeb=yes\nHealth=/healthz\nEnabled=no\n[Service]\nEnvironment=PORT=8338\n";
        let unit = read("web.service", text).unwrap().unwrap();
        assert_eq!(
            (
                unit.id.as_str(),
                unit.name.as_str(),
                unit.web,
                unit.port,
                unit.health_path.as_deref(),
                unit.enabled
            ),
            (
                "web-1",
                "Web One",
                true,
                Some(8338),
                Some("/healthz"),
                false
            )
        );
    }

    #[test]
    fn the_name_falls_back_to_the_description_and_then_the_id() {
        let cases = [
            ("[Unit]\nDescription=Backup\n[X-Hearth]\n", "Backup"),
            ("[X-Hearth]\nId=b\n", "b"),
        ];
        for (text, expected) in cases {
            assert_eq!(
                read("x.timer", text).unwrap().unwrap().name,
                expected,
                "{text}"
            );
        }
    }

    #[test]
    fn the_port_is_the_last_port_in_the_service_environment() {
        let cases = [
            ("Environment=PORT=8338", Some(8338)),
            ("Environment=\"PORT=1\" \"X=a b\"", Some(1)),
            ("Environment='X=a PORT=2' PORT=3", Some(3)),
            ("Environment=A=1 PORT=4\nEnvironment=PORT=5", Some(5)),
            ("Environment=PORT=6\nEnvironment=", None),
            ("Environment=X=\\\"PORT=7", None),
            ("Environment=XPORT=8", None),
        ];
        for (environment, expected) in cases {
            let text = format!("[X-Hearth]\n[Service]\n{environment}\n");
            assert_eq!(
                read("a.service", &text).unwrap().unwrap().port,
                expected,
                "{environment}"
            );
        }
    }

    #[test]
    fn a_timer_has_no_port() {
        let text = "[X-Hearth]\n[Service]\nEnvironment=PORT=8338\n";
        assert_eq!(read("a.timer", text).unwrap().unwrap().port, None);
    }

    #[test]
    fn invalid_sections_report_their_reason() {
        let cases: [(&str, &str, Expect); 15] = [
            ("Bad.service", "", |e| matches!(e, Error::InvalidId { .. })),
            ("a.service", "Id=-a", |e| {
                matches!(e, Error::InvalidId { .. })
            }),
            ("a.service", "Id=a_b", |e| {
                matches!(e, Error::InvalidId { .. })
            }),
            ("a.service", "Id=", |e| matches!(e, Error::InvalidId { .. })),
            ("a@1.service", "", |e| matches!(e, Error::InvalidId { .. })),
            ("api.service", "", |e| matches!(e, Error::ReservedId { .. })),
            ("a.service", "Id=assets", |e| {
                matches!(e, Error::ReservedId { .. })
            }),
            ("a.service", "Web=maybe", |e| {
                matches!(e, Error::InvalidBoolean { key: "Web", .. })
            }),
            ("a.service", "Enabled=2", |e| {
                matches!(e, Error::InvalidBoolean { key: "Enabled", .. })
            }),
            ("a.service", "Enable=no", |e| {
                matches!(e, Error::UnknownKey { .. })
            }),
            ("a.service", "id=a", |e| {
                matches!(e, Error::UnknownKey { .. })
            }),
            ("a.service", "Health=health", |e| {
                matches!(e, Error::InvalidHealth { .. })
            }),
            ("a.service", "Web=yes", |e| matches!(e, Error::MissingPort)),
            ("a.timer", "Health=/h\n[Service]\nEnvironment=PORT=1", |e| {
                matches!(e, Error::MissingPort)
            }),
            ("a.service", "[Service]\nEnvironment=PORT=0", |e| {
                matches!(e, Error::InvalidPort { .. })
            }),
        ];
        for (unit, body, expected) in cases {
            let error = read(unit, &format!("[X-Hearth]\n{body}\n"))
                .unwrap()
                .unwrap_err();
            assert!(expected(&error), "{unit} {body}: {error:?}");
        }
    }

    #[test]
    fn a_port_out_of_range_is_invalid() {
        for port in ["65536", "x", ""] {
            let text = format!("[X-Hearth]\n[Service]\nEnvironment=PORT={port}\n");
            assert!(
                matches!(
                    read("a.service", &text).unwrap(),
                    Err(Error::InvalidPort { .. })
                ),
                "{port}"
            );
        }
    }
    #[test]
    fn every_systemd_spelling_of_a_boolean_is_accepted_in_any_case() {
        let cases = [
            ("1", true),
            ("yes", true),
            ("Y", true),
            ("TRUE", true),
            ("t", true),
            ("On", true),
            ("0", false),
            ("No", false),
            ("n", false),
            ("false", false),
            ("F", false),
            ("OFF", false),
        ];
        for (value, expected) in cases {
            assert_eq!(
                boolean("Web", Some(value), !expected).unwrap(),
                expected,
                "{value}"
            );
        }
        for value in ["", "2", "yess", "enabled", " yes"] {
            assert!(
                matches!(
                    boolean("Web", Some(value), true),
                    Err(Error::InvalidBoolean { .. })
                ),
                "{value:?}"
            );
        }
    }
}
