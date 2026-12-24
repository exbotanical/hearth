use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

use super::error::Error;
use super::ini::Document;
use super::unit::Unit;

/// A unit file that has an `[X-Hearth]` section that is invalid, or whose id another unit
/// shares, and which no command acts on.
#[derive(Debug)]
pub struct Invalid {
    pub unit: String,
    pub path: PathBuf,
    pub error: Error,
}

/// Every unit file that the patterns match and that opts in, in path order.
#[derive(Debug, Default)]
pub struct Registry {
    pub units: Vec<Unit>,
    pub invalid: Vec<Invalid>,
}

impl Registry {
    /// Reads every file that `patterns` match. Masked units, which are links to `/dev/null`, and
    /// files without an `[X-Hearth]` section are left out.
    pub fn scan(patterns: &[String]) -> Result<Self, Error> {
        let mut registry = Self::default();
        let mut paths = BTreeSet::new();
        for pattern in patterns {
            let matches = glob::glob(pattern).map_err(|source| Error::InvalidGlob {
                pattern: pattern.clone(),
                source,
            })?;
            for entry in matches {
                match entry {
                    Ok(path) => {
                        paths.insert(path);
                    }
                    Err(error) => registry.invalid.push(Invalid {
                        unit: file_name(error.path()),
                        path: error.path().to_path_buf(),
                        error: Error::Read {
                            path: error.path().to_path_buf(),
                            source: error.into(),
                        },
                    }),
                }
            }
        }
        for path in paths {
            registry.add(&path);
        }
        registry.reject_duplicates();
        Ok(registry)
    }

    /// The valid unit with the id `id`.
    pub fn find(&self, id: &str) -> Option<&Unit> {
        self.units.iter().find(|unit| unit.id == id)
    }

    fn add(&mut self, matched: &Path) {
        let unit = file_name(matched);
        let read = |path: &Path| {
            fs::read_to_string(path).map_err(|source| Error::Read {
                path: path.to_path_buf(),
                source,
            })
        };
        let resolved = match fs::canonicalize(matched) {
            Ok(resolved) if resolved == Path::new("/dev/null") => return,
            Ok(resolved) => resolved,
            Err(source) => {
                let error = Error::Read {
                    path: matched.to_path_buf(),
                    source,
                };
                return self.reject(unit, matched.to_path_buf(), error);
            }
        };
        let parsed = read(&resolved).and_then(|text| Document::parse(&text));
        let result = match parsed {
            Ok(document) => Unit::from_document(&unit, resolved.clone(), &document),
            Err(error) => Some(Err(error)),
        };
        match result {
            None => {}
            Some(Ok(valid)) => self.units.push(valid),
            Some(Err(error)) => self.reject(unit, resolved, error),
        }
    }

    fn reject(&mut self, unit: String, path: PathBuf, error: Error) {
        self.invalid.push(Invalid { unit, path, error });
    }

    /// Moves every unit whose id another unit shares to the invalid units, since neither is the
    /// one to act on.
    fn reject_duplicates(&mut self) {
        let mut counts = HashMap::<String, usize>::new();
        for unit in &self.units {
            *counts.entry(unit.id.clone()).or_default() += 1;
        }
        let (unique, duplicated) = std::mem::take(&mut self.units)
            .into_iter()
            .partition(|unit| counts[&unit.id] == 1);
        self.units = unique;
        for unit in duplicated {
            let error = Error::DuplicateId {
                id: unit.id.clone(),
            };
            self.reject(unit.systemd_name, unit.path, error);
        }
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::{PermissionsExt, symlink};

    use super::*;

    struct Dir(tempfile::TempDir);

    impl Dir {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }

        fn path(&self, relative: &str) -> PathBuf {
            self.0.path().join(relative)
        }

        fn write(&self, relative: &str, text: &str) {
            let path = self.path(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn scan(&self, patterns: &[&str]) -> Registry {
            let patterns: Vec<String> = patterns
                .iter()
                .map(|pattern| self.path(pattern).to_str().unwrap().to_owned())
                .collect();
            Registry::scan(&patterns).unwrap()
        }

        fn canonical(&self, relative: &str) -> PathBuf {
            fs::canonicalize(self.path(relative)).unwrap()
        }
    }

    fn ids(registry: &Registry) -> Vec<&str> {
        registry.units.iter().map(|unit| unit.id.as_str()).collect()
    }

    #[test]
    fn scan_keeps_opted_in_files_that_any_pattern_matches_once() {
        let dir = Dir::new();
        dir.write("user/b.service", "[X-Hearth]\n");
        dir.write("user/a.timer", "[X-Hearth]\n");
        dir.write("user/plain.service", "[Service]\nExecStart=/bin/true\n");
        dir.write("user/c.socket", "[X-Hearth]\n");
        let registry = dir.scan(&["user/*.service", "user/*.timer", "user/b.*"]);
        assert_eq!(ids(&registry), ["a", "b"]);
        assert!(registry.invalid.is_empty());
    }

    #[test]
    fn scan_leaves_out_masked_units_and_resolves_linked_ones() {
        let dir = Dir::new();
        dir.write("elsewhere/real.service", "[X-Hearth]\nId=linked\n");
        fs::create_dir_all(dir.path("user")).unwrap();
        symlink("/dev/null", dir.path("user/masked.service")).unwrap();
        symlink(
            dir.path("elsewhere/real.service"),
            dir.path("user/link.service"),
        )
        .unwrap();
        let registry = dir.scan(&["user/*.service"]);
        assert_eq!(registry.units.len(), 1);
        let unit = &registry.units[0];
        assert_eq!(
            (unit.systemd_name.as_str(), unit.path.clone()),
            ("link.service", dir.canonical("elsewhere/real.service"))
        );
    }

    #[test]
    fn scan_reports_unreadable_invalid_and_duplicate_units() {
        let dir = Dir::new();
        dir.write("user/a.service", "[X-Hearth]\nId=same\n");
        dir.write("user/b.service", "[X-Hearth]\nId=same\n");
        dir.write("user/c.service", "[X-Hearth]\nWeb=maybe\n");
        dir.write("user/d.service", "[X-Hearth\n");
        dir.write("user/e.service", "[X-Hearth]\n");
        fs::create_dir_all(dir.path("user/f.service")).unwrap();
        symlink(dir.path("missing"), dir.path("user/g.service")).unwrap();
        let registry = dir.scan(&["user/*.service"]);
        assert_eq!(ids(&registry), ["e"]);
        let invalid: Vec<(&str, &str)> = registry
            .invalid
            .iter()
            .map(|invalid| {
                let variant = match invalid.error {
                    Error::DuplicateId { .. } => "DuplicateId",
                    Error::InvalidBoolean { .. } => "InvalidBoolean",
                    Error::Syntax { .. } => "Syntax",
                    Error::Read { .. } => "Read",
                    _ => "other",
                };
                (invalid.unit.as_str(), variant)
            })
            .collect();
        assert_eq!(
            invalid,
            [
                ("c.service", "InvalidBoolean"),
                ("d.service", "Syntax"),
                ("f.service", "Read"),
                ("g.service", "Read"),
                ("a.service", "DuplicateId"),
                ("b.service", "DuplicateId"),
            ]
        );
    }

    #[test]
    fn scan_reports_an_unreadable_directory() {
        let dir = Dir::new();
        dir.write("user/locked/a.service", "[X-Hearth]\n");
        fs::set_permissions(dir.path("user/locked"), fs::Permissions::from_mode(0o000)).unwrap();
        let registry = dir.scan(&["user/*/*.service"]);
        fs::set_permissions(dir.path("user/locked"), fs::Permissions::from_mode(0o755)).unwrap();
        assert!(
            registry
                .invalid
                .iter()
                .all(|invalid| matches!(invalid.error, Error::Read { .. }))
        );
    }

    #[test]
    fn an_invalid_pattern_is_an_error() {
        assert!(matches!(
            Registry::scan(&["/a/[".into()]),
            Err(Error::InvalidGlob { .. })
        ));
    }

    #[test]
    fn find_returns_only_valid_units() {
        let dir = Dir::new();
        dir.write("a.service", "[X-Hearth]\n");
        dir.write("b.service", "[X-Hearth]\nWeb=yes\n");
        let registry = dir.scan(&["*.service"]);
        assert_eq!(
            registry.find("a").map(|unit| unit.systemd_name.as_str()),
            Some("a.service")
        );
        assert!(registry.find("b").is_none());
    }
}
