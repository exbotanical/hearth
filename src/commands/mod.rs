pub mod apply;
pub mod list;
pub mod serve;

use std::io::Write;
use std::path::Path;

use crate::engine::config::Config;
use crate::engine::error::Error;
use crate::engine::registry::Registry;
use crate::engine::status::InvalidUnit;

/// The configuration that every command reads.
#[derive(Debug, Clone)]
pub struct Context {
    pub config: Config,
}

impl Context {
    pub fn load(config: Option<&Path>) -> Result<Self, Error> {
        let dirs = crate::engine::paths::Dirs::from_env()?;
        let config = Config::load(config, &dirs)?;
        Ok(Self { config })
    }

    /// Scans the configured patterns and prints each invalid unit to `err`.
    fn scan(&self, err: &mut impl Write) -> Result<Registry, Error> {
        let registry = Registry::scan(&self.config.units)?;
        for invalid in registry.invalid.iter().map(InvalidUnit::from) {
            writeln!(
                err,
                "hearth: {} ({}): {}",
                invalid.unit,
                invalid.path.display(),
                invalid.reason
            )
            .map_err(Error::Stdout)?;
        }
        Ok(registry)
    }
}
