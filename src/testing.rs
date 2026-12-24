//! Fixtures that tests across modules share.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use crate::commands::Context;
use crate::engine::config::Config;

/// A directory of unit files and a context whose patterns match its `*.service` and `*.timer`
/// files.
pub struct Units {
    pub dir: TempDir,
    pub context: Context,
}

impl Units {
    pub fn new(files: &[(&str, &str)]) -> Self {
        let dir = tempfile::tempdir().unwrap();
        let pattern = |extension| format!("{}/*.{extension}", dir.path().display());
        let context = Context {
            config: Config {
                listen: "127.0.0.1:8340".parse().unwrap(),
                host: "hearth".into(),
                units: vec![pattern("service"), pattern("timer")],
            },
        };
        let units = Self { dir, context };
        for (name, text) in files {
            units.write(name, text);
        }
        units
    }

    /// The unit file `name` with every symbolic link resolved, as the registry reports it.
    pub fn path(&self, name: &str) -> PathBuf {
        fs::canonicalize(self.dir.path()).unwrap().join(name)
    }

    pub fn write(&self, name: &str, text: &str) {
        fs::write(self.dir.path().join(name), text).unwrap();
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap()
    }
}
