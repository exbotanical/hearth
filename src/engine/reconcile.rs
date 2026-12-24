use std::fmt;

use super::error::Error;
use super::systemd::Systemd;
use super::unit::Unit;

/// A change that bringing a unit to its `Enabled=` setting made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Enabled,
    Started,
    Stopped,
    Disabled,
}

impl fmt::Display for Change {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Enabled => "enabled",
            Self::Started => "started",
            Self::Stopped => "stopped",
            Self::Disabled => "disabled",
        })
    }
}

/// Enables and starts a unit set to `Enabled=yes`, or stops and disables one set to
/// `Enabled=no`, and returns the changes that made. The manager reloads after a unit file's
/// links change, as `systemctl enable` and `systemctl disable` do.
pub async fn reconcile(systemd: &impl Systemd, unit: &Unit) -> Result<Vec<Change>, Error> {
    let name = unit.systemd_name.as_str();
    let active = systemd.state(name).await?.is_active();
    let mut changes = Vec::new();
    if unit.enabled {
        if systemd.enable(name).await? {
            systemd.daemon_reload().await?;
            changes.push(Change::Enabled);
        }
        if !active {
            systemd.start(name).await?;
            changes.push(Change::Started);
        }
    } else {
        if active {
            systemd.stop(name).await?;
            changes.push(Change::Stopped);
        }
        if systemd.disable(name).await? {
            systemd.daemon_reload().await?;
            changes.push(Change::Disabled);
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::systemd::fake::{Fake, FakeUnit};

    fn unit(enabled: bool) -> Unit {
        Unit {
            id: "a".into(),
            name: "a".into(),
            systemd_name: "a.service".into(),
            path: "/a.service".into(),
            web: false,
            port: None,
            health_path: None,
            enabled,
        }
    }

    #[tokio::test]
    async fn reconcile_changes_only_what_differs_from_the_setting() {
        let mut running_disabled = FakeUnit::running(7);
        running_disabled.enabled = false;
        let mut stopped_enabled = FakeUnit::stopped();
        stopped_enabled.enabled = true;
        let cases = [
            (
                FakeUnit::stopped(),
                true,
                vec![Change::Enabled, Change::Started],
                true,
            ),
            (FakeUnit::running(7), true, vec![], true),
            (
                FakeUnit::with_state("failed", "failed"),
                true,
                vec![Change::Started],
                true,
            ),
            (running_disabled, true, vec![Change::Enabled], true),
            (
                FakeUnit::running(7),
                false,
                vec![Change::Stopped, Change::Disabled],
                false,
            ),
            (FakeUnit::stopped(), false, vec![], false),
            (stopped_enabled, false, vec![Change::Disabled], false),
        ];
        for (before, enabled, expected, active_after) in cases {
            let fake = Fake::new([("a.service", before.clone())]);
            let changes = reconcile(&fake, &unit(enabled)).await.unwrap();
            let after = fake.unit("a.service");
            assert_eq!(
                (changes, after.enabled, after.state.is_active()),
                (expected, enabled, active_after),
                "{before:?} {enabled}"
            );
        }
    }

    #[tokio::test]
    async fn reconcile_reloads_after_links_change() {
        let fake = Fake::new([("a.service", FakeUnit::stopped())]);
        reconcile(&fake, &unit(true)).await.unwrap();
        reconcile(&fake, &unit(true)).await.unwrap();
        assert_eq!(fake.reloads(), 1);
    }

    #[tokio::test]
    async fn reconcile_reports_a_unit_the_manager_lacks() {
        let fake = Fake::new([]);
        assert!(matches!(
            reconcile(&fake, &unit(true)).await,
            Err(Error::NoSuchUnit { .. })
        ));
    }

    #[test]
    fn changes_display_as_past_tense_verbs() {
        let changes = [
            Change::Enabled,
            Change::Started,
            Change::Stopped,
            Change::Disabled,
        ];
        let words: Vec<String> = changes.iter().map(ToString::to_string).collect();
        assert_eq!(words, ["enabled", "started", "stopped", "disabled"]);
    }
}
