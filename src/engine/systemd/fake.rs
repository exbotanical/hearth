use std::collections::BTreeMap;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex};

use super::{Systemd, UnitState};
use crate::engine::error::Error;

/// An in-memory systemd user manager. Like systemd, it reports a unit it does not know as
/// inactive, and fails to enable, disable, start, or stop one.
#[derive(Debug, Clone, Default)]
pub struct Fake {
    inner: Arc<Mutex<Manager>>,
}

#[derive(Debug, Default)]
struct Manager {
    units: BTreeMap<String, FakeUnit>,
    reloads: usize,
    next_pid: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FakeUnit {
    pub state: UnitState,
    pub enabled: bool,
}

impl FakeUnit {
    pub fn running(pid: u32) -> Self {
        Self {
            state: state("active", "running", Some(pid)),
            enabled: true,
        }
    }

    pub fn stopped() -> Self {
        Self {
            state: state("inactive", "dead", None),
            enabled: false,
        }
    }

    pub fn with_state(active_state: &str, sub_state: &str) -> Self {
        Self {
            state: state(active_state, sub_state, None),
            enabled: true,
        }
    }
}

impl Fake {
    pub fn new(units: impl IntoIterator<Item = (&'static str, FakeUnit)>) -> Self {
        let fake = Self::default();
        {
            let mut manager = fake.lock();
            manager.units = units
                .into_iter()
                .map(|(name, unit)| (name.to_owned(), unit))
                .collect();
            manager.next_pid = 1000;
        }
        fake
    }

    pub fn unit(&self, name: &str) -> FakeUnit {
        self.lock().units[name].clone()
    }

    pub fn reloads(&self) -> usize {
        self.lock().reloads
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Manager> {
        self.inner.lock().unwrap()
    }

    fn change<T>(
        &self,
        name: &str,
        apply: impl FnOnce(&mut FakeUnit, u32) -> T,
    ) -> Result<T, Error> {
        let mut manager = self.lock();
        manager.next_pid += 1;
        let pid = manager.next_pid;
        let unit = manager
            .units
            .get_mut(name)
            .ok_or_else(|| Error::NoSuchUnit {
                name: name.to_owned(),
            })?;
        Ok(apply(unit, pid))
    }
}

impl Systemd for Fake {
    fn daemon_reload(&self) -> impl Future<Output = Result<(), Error>> + Send {
        self.lock().reloads += 1;
        ready(Ok(()))
    }

    fn state(&self, unit: &str) -> impl Future<Output = Result<UnitState, Error>> + Send {
        let state = self
            .lock()
            .units
            .get(unit)
            .map_or_else(|| FakeUnit::stopped().state, |unit| unit.state.clone());
        ready(Ok(state))
    }

    fn enable(&self, unit: &str) -> impl Future<Output = Result<bool, Error>> + Send {
        ready(self.change(unit, |unit, _| !std::mem::replace(&mut unit.enabled, true)))
    }

    fn disable(&self, unit: &str) -> impl Future<Output = Result<bool, Error>> + Send {
        ready(self.change(unit, |unit, _| std::mem::replace(&mut unit.enabled, false)))
    }

    fn start(&self, unit: &str) -> impl Future<Output = Result<(), Error>> + Send {
        ready(self.change(unit, |unit, pid| {
            unit.state = state("active", "running", Some(pid));
        }))
    }

    fn stop(&self, unit: &str) -> impl Future<Output = Result<(), Error>> + Send {
        ready(self.change(unit, |unit, _| {
            unit.state = state("inactive", "dead", None);
        }))
    }
}

pub fn state(active_state: &str, sub_state: &str, pid: Option<u32>) -> UnitState {
    UnitState {
        active_state: active_state.to_owned(),
        sub_state: sub_state.to_owned(),
        pid,
    }
}
