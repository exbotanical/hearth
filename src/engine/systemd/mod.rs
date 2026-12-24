pub mod dbus;
#[cfg(test)]
pub mod fake;

use std::future::Future;

use serde::Serialize;

use super::error::Error;

/// The run state of a unit as the systemd manager reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnitState {
    pub active_state: String,
    pub sub_state: String,
    /// The main process of a running service.
    pub pid: Option<u32>,
}

impl UnitState {
    /// Whether the unit is up or on its way up, so that starting it would change nothing.
    pub fn is_active(&self) -> bool {
        matches!(
            self.active_state.as_str(),
            "active" | "activating" | "reloading" | "refreshing"
        )
    }
}

/// The operations of the systemd user manager that units are managed through.
pub trait Systemd: Send + Sync + 'static {
    /// Reloads every unit file.
    fn daemon_reload(&self) -> impl Future<Output = Result<(), Error>> + Send;

    fn state(&self, unit: &str) -> impl Future<Output = Result<UnitState, Error>> + Send;

    /// Enables the unit file, and returns whether that changed any symbolic link.
    fn enable(&self, unit: &str) -> impl Future<Output = Result<bool, Error>> + Send;

    /// Disables the unit file, and returns whether that changed any symbolic link.
    fn disable(&self, unit: &str) -> impl Future<Output = Result<bool, Error>> + Send;

    fn start(&self, unit: &str) -> impl Future<Output = Result<(), Error>> + Send;

    fn stop(&self, unit: &str) -> impl Future<Output = Result<(), Error>> + Send;
}
