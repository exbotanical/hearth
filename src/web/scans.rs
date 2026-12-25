use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use super::blocking;
use crate::engine::error::Error;
use crate::engine::registry::Registry;

/// The latest scan of the unit files, which requests reuse while it is younger than `fresh_for`,
/// so that a page and the requests for its assets, which the proxy forwards, share one scan.
pub struct Scans {
    patterns: Vec<String>,
    fresh_for: Duration,
    latest: Mutex<Option<(Instant, Arc<Registry>)>>,
}

impl Scans {
    pub fn new(patterns: Vec<String>, fresh_for: Duration) -> Self {
        Self {
            patterns,
            fresh_for,
            latest: Mutex::new(None),
        }
    }

    /// The latest scan when it is younger than `fresh_for`, else a new one.
    pub async fn recent(&self) -> Result<Arc<Registry>, Error> {
        let latest = self
            .latest
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        match latest {
            Some((scanned, registry)) if scanned.elapsed() < self.fresh_for => Ok(registry),
            _ => self.fresh().await,
        }
    }

    /// A new scan, which later requests reuse.
    pub async fn fresh(&self) -> Result<Arc<Registry>, Error> {
        let patterns = self.patterns.clone();
        let registry = Arc::new(blocking(move || Registry::scan(&patterns)).await?);
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((Instant::now(), Arc::clone(&registry)));
        Ok(registry)
    }

    /// Drops the latest scan, after a change to a unit file, so that the next request scans.
    pub fn forget(&self) {
        *self.latest.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Units;

    fn ids(registry: &Registry) -> Vec<String> {
        registry.units.iter().map(|unit| unit.id.clone()).collect()
    }

    #[tokio::test]
    async fn recent_reuses_a_young_scan_until_it_is_forgotten() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        let scans = Scans::new(
            units.context.config.units.clone(),
            Duration::from_secs(3600),
        );
        assert_eq!(ids(&scans.recent().await.unwrap()), ["a"]);
        units.write("b.service", "[X-Hearth]\n");
        assert_eq!(ids(&scans.recent().await.unwrap()), ["a"]);
        scans.forget();
        assert_eq!(ids(&scans.recent().await.unwrap()), ["a", "b"]);
        units.write("c.service", "[X-Hearth]\n");
        assert_eq!(ids(&scans.fresh().await.unwrap()), ["a", "b", "c"]);
    }

    #[tokio::test]
    async fn recent_scans_again_once_the_scan_is_old() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        let scans = Scans::new(units.context.config.units.clone(), Duration::ZERO);
        assert_eq!(ids(&scans.recent().await.unwrap()), ["a"]);
        units.write("b.service", "[X-Hearth]\n");
        assert_eq!(ids(&scans.recent().await.unwrap()), ["a", "b"]);
    }
}
