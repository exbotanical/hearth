use std::env;
use std::ffi::OsString;
use std::path::PathBuf;

use super::error::Error;

/// The home and configuration directories, read from the environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dirs {
    pub home: String,
    pub config: PathBuf,
}

impl Dirs {
    /// Reads `HOME` and `XDG_CONFIG_HOME`. The XDG Base Directory specification makes a relative
    /// XDG path invalid, so such a value is ignored.
    pub fn from_env() -> Result<Self, Error> {
        Self::from_vars(env::var_os("HOME"), env::var_os("XDG_CONFIG_HOME"))
    }

    fn from_vars(home: Option<OsString>, config: Option<OsString>) -> Result<Self, Error> {
        let home = home
            .filter(|value| !value.is_empty())
            .ok_or(Error::NoHome)?
            .into_string()
            .map_err(|_| Error::NonUtf8Home)?;
        let config = config
            .map(PathBuf::from)
            .filter(|path| path.is_absolute())
            .unwrap_or_else(|| PathBuf::from(&home).join(".config"));
        Ok(Self { home, config })
    }

    /// Replaces a leading `~` with the home directory.
    pub fn expand(&self, path: &str) -> String {
        if path == "~" {
            return self.home.clone();
        }
        match path.strip_prefix("~/") {
            Some(rest) => format!("{}/{rest}", self.home.trim_end_matches('/')),
            None => path.to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::ffi::OsStringExt;

    use super::*;

    #[test]
    fn xdg_config_home_replaces_the_default_only_when_absolute() {
        let cases = [
            (None, "/home/u/.config"),
            (Some("/x/config"), "/x/config"),
            (Some("relative"), "/home/u/.config"),
            (Some(""), "/home/u/.config"),
        ];
        for (config, expected) in cases {
            let dirs = Dirs::from_vars(Some("/home/u".into()), config.map(Into::into)).unwrap();
            assert_eq!(dirs.config, PathBuf::from(expected), "{config:?}");
        }
    }

    #[test]
    fn a_missing_empty_or_non_utf8_home_is_an_error() {
        let cases = [
            (None, "NoHome"),
            (Some(OsString::new()), "NoHome"),
            (Some(OsString::from_vec(vec![0xff])), "NonUtf8Home"),
        ];
        for (home, expected) in cases {
            let variant = match Dirs::from_vars(home, None) {
                Err(Error::NoHome) => "NoHome",
                Err(Error::NonUtf8Home) => "NonUtf8Home",
                other => panic!("{other:?}"),
            };
            assert_eq!(variant, expected);
        }
    }

    #[test]
    fn expand_replaces_only_a_leading_tilde() {
        let dirs = Dirs::from_vars(Some("/home/u/".into()), None).unwrap();
        let cases = [
            ("~", "/home/u/"),
            ("~/a/*.service", "/home/u/a/*.service"),
            ("/abs/*.timer", "/abs/*.timer"),
            ("~user/x", "~user/x"),
        ];
        for (path, expected) in cases {
            assert_eq!(dirs.expand(path), expected, "{path}");
        }
    }
}
