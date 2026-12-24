use std::io::Write;

use serde::Serialize;

use super::Context;
use crate::engine::error::Error;
use crate::engine::status::{InvalidUnit, UnitStatus, statuses};
use crate::engine::systemd::Systemd;

const HEADER: [&str; 7] = ["ID", "NAME", "PATH", "ACTIVE", "PID", "PORT", "ENABLED"];

#[derive(Serialize)]
struct Listing {
    units: Vec<UnitStatus>,
    invalid: Vec<InvalidUnit>,
}

/// Prints each valid unit with its state, as an aligned table or as JSON, and each invalid unit
/// to `err`.
pub async fn run(
    context: &Context,
    systemd: &impl Systemd,
    json: bool,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<(), Error> {
    let registry = context.scan(err)?;
    let units = statuses(systemd, &registry).await?;
    if json {
        let listing = Listing {
            units,
            invalid: registry.invalid.iter().map(InvalidUnit::from).collect(),
        };
        serde_json::to_writer_pretty(&mut *out, &listing).map_err(Error::Json)?;
        writeln!(out).map_err(Error::Stdout)
    } else {
        let rows: Vec<[String; 7]> = units.iter().map(row).collect();
        write_table(out, &rows)
    }
}

fn row(status: &UnitStatus) -> [String; 7] {
    let optional = |value: Option<String>| value.unwrap_or_else(|| "-".to_owned());
    [
        status.unit.id.clone(),
        status.unit.name.clone(),
        status.unit.path.display().to_string(),
        format!("{} ({})", status.state.active_state, status.state.sub_state),
        optional(status.state.pid.map(|pid| pid.to_string())),
        optional(status.unit.port.map(|port| port.to_string())),
        (if status.unit.enabled { "yes" } else { "no" }).to_owned(),
    ]
}

/// Writes the header and the rows with each column padded to its widest cell.
fn write_table(out: &mut impl Write, rows: &[[String; 7]]) -> Result<(), Error> {
    let header = HEADER.map(String::from);
    let mut widths = [0; 7];
    for cells in std::iter::once(&header).chain(rows) {
        for (width, cell) in widths.iter_mut().zip(cells) {
            *width = (*width).max(cell.chars().count());
        }
    }
    for cells in std::iter::once(&header).chain(rows) {
        let line: Vec<String> = cells
            .iter()
            .zip(widths)
            .map(|(cell, width)| format!("{cell:width$}"))
            .collect();
        writeln!(out, "{}", line.join("  ").trim_end()).map_err(Error::Stdout)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::systemd::fake::{Fake, FakeUnit};
    use crate::testing::Units;

    async fn list(units: &Units, fake: &Fake, json: bool) -> (String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        run(&units.context, fake, json, &mut out, &mut err)
            .await
            .unwrap();
        (
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn fixture() -> (Units, Fake) {
        let units = Units::new(&[
            (
                "web.service",
                "[X-Hearth]\nName=Web app\nWeb=yes\n[Service]\nEnvironment=PORT=8338\n",
            ),
            ("backup.timer", "[X-Hearth]\nEnabled=no\n"),
            ("bad.service", "[X-Hearth]\nWeb=yes\n"),
        ]);
        let fake = Fake::new([("web.service", FakeUnit::running(42))]);
        (units, fake)
    }

    #[tokio::test]
    async fn list_prints_an_aligned_table_and_reports_invalid_units() {
        let (units, fake) = fixture();
        let (out, err) = list(&units, &fake, false).await;
        let backup = units.path("backup.timer").display().to_string();
        let web = units.path("web.service").display().to_string();
        let width = backup.len().max(web.len());
        let expected = format!(
            "ID      NAME     {path:width$}  ACTIVE            PID  PORT  ENABLED\n\
             backup  backup   {backup:width$}  inactive (dead)   -    -     no\n\
             web     Web app  {web:width$}  active (running)  42   8338  yes\n",
            path = "PATH",
        );
        assert_eq!(out, expected);
        assert_eq!(err.lines().count(), 1);
        assert!(err.contains("bad.service"));
    }

    #[tokio::test]
    async fn list_prints_json() {
        let (units, fake) = fixture();
        let (out, _) = list(&units, &fake, true).await;
        let listing: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(
            listing["units"][1],
            serde_json::json!({
                "id": "web",
                "name": "Web app",
                "systemd_name": "web.service",
                "path": units.path("web.service"),
                "web": true,
                "port": 8338,
                "health_path": null,
                "enabled": true,
                "active_state": "active",
                "sub_state": "running",
                "pid": 42,
            })
        );
        assert_eq!(listing["invalid"][0]["unit"], "bad.service");
    }
}
