use std::io::Write;

use super::Context;
use crate::engine::error::Error;
use crate::engine::reconcile::reconcile;
use crate::engine::systemd::Systemd;

/// Brings every valid unit to its `Enabled=` setting, and prints one line per change.
pub async fn run(
    context: &Context,
    systemd: &impl Systemd,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), Error> {
    let registry = context.scan(err)?;
    systemd.daemon_reload().await?;
    for unit in &registry.units {
        for change in reconcile(systemd, unit).await? {
            writeln!(out, "{}: {change}", unit.id).map_err(Error::Stdout)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::systemd::fake::{Fake, FakeUnit};
    use crate::testing::Units;

    async fn apply(units: &Units, fake: &Fake) -> String {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        run(&units.context, fake, &mut out, &mut err).await.unwrap();
        String::from_utf8(out).unwrap()
    }

    #[tokio::test]
    async fn apply_reports_each_change_once() {
        let units = Units::new(&[
            ("on.service", "[X-Hearth]\n"),
            ("off.timer", "[X-Hearth]\nEnabled=no\n"),
            ("bad.service", "[X-Hearth]\nId=api\n"),
        ]);
        let fake = Fake::new([
            ("on.service", FakeUnit::stopped()),
            ("off.timer", FakeUnit::running(1)),
            ("bad.service", FakeUnit::stopped()),
        ]);
        assert_eq!(
            apply(&units, &fake).await,
            "off: stopped\noff: disabled\non: enabled\non: started\n"
        );
        assert_eq!(apply(&units, &fake).await, "");
        assert_eq!(fake.unit("bad.service"), FakeUnit::stopped());
    }

    #[tokio::test]
    async fn apply_stops_at_a_unit_the_manager_lacks() {
        let units = Units::new(&[("gone.service", "[X-Hearth]\n")]);
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let result = run(&units.context, &Fake::new([]), &mut out, &mut err).await;
        assert!(matches!(result, Err(Error::NoSuchUnit { .. })));
    }
}
