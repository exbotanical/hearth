use std::path::PathBuf;

use futures_util::future::try_join_all;
use serde::Serialize;

use super::error::Error;
use super::registry::{Invalid, Registry};
use super::systemd::{Systemd, UnitState};
use super::unit::Unit;

/// A valid unit and its run state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnitStatus {
    #[serde(flatten)]
    pub unit: Unit,
    #[serde(flatten)]
    pub state: UnitState,
}

/// An invalid unit and the reason it is invalid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InvalidUnit {
    pub unit: String,
    pub path: PathBuf,
    pub reason: String,
}

impl From<&Invalid> for InvalidUnit {
    fn from(invalid: &Invalid) -> Self {
        Self {
            unit: invalid.unit.clone(),
            path: invalid.path.clone(),
            reason: invalid.error.report(),
        }
    }
}

/// Queries the state of every valid unit of `registry` concurrently.
pub async fn statuses(
    systemd: &impl Systemd,
    registry: &Registry,
) -> Result<Vec<UnitStatus>, Error> {
    try_join_all(registry.units.iter().map(|unit| async {
        let state = systemd.state(&unit.systemd_name).await?;
        Ok::<_, Error>(UnitStatus {
            unit: unit.clone(),
            state,
        })
    }))
    .await
}
