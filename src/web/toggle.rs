use axum::Form;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use serde::Deserialize;

use super::{AppState, ServerError, blocking};
use crate::engine::edit::set_enabled;
use crate::engine::reconcile::reconcile;
use crate::engine::systemd::Systemd;
use crate::engine::unit::Unit;

#[derive(Debug, Deserialize)]
pub struct Toggle {
    enabled: Setting,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Setting {
    Yes,
    No,
}

/// Writes `Enabled=` into the file of the unit `id`, found in a fresh scan, then reloads the
/// manager and brings the unit to the setting, and redirects to the dashboard. The edit drops
/// the scan that requests share, so the dashboard shows the new setting.
pub async fn toggle<S: Systemd>(
    State(state): State<AppState<S>>,
    Path(id): Path<String>,
    Form(toggle): Form<Toggle>,
) -> Result<Response, ServerError> {
    let registry = state.scans.fresh().await?;
    let Some(unit) = registry.find(&id) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let unit = Unit {
        enabled: toggle.enabled == Setting::Yes,
        ..unit.clone()
    };
    let (path, enabled) = (unit.path.clone(), unit.enabled);
    blocking(move || set_enabled(&path, enabled)).await?;
    state.scans.forget();
    state.systemd.daemon_reload().await?;
    reconcile(&*state.systemd, &unit).await?;
    Ok(Redirect::to("/").into_response())
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, header};

    use super::*;
    use crate::engine::systemd::fake::{Fake, FakeUnit};
    use crate::testing::Units;
    use crate::web::tests::{app, send};

    fn post(id: &str, body: &'static str) -> Request<Body> {
        Request::post(format!("/units/{id}/enabled"))
            .header(header::ORIGIN, "http://hearth")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body))
            .unwrap()
    }

    #[tokio::test]
    async fn toggling_off_edits_the_file_and_stops_and_disables_the_unit() {
        let units = Units::new(&[("a.service", "# keep\n[X-Hearth]\nEnabled=yes\n")]);
        let fake = Fake::new([("a.service", FakeUnit::running(3))]);
        let (status, headers, _) = send(app(&units, &fake), post("a", "enabled=no")).await;
        assert_eq!(
            (status, headers[header::LOCATION].to_str().unwrap()),
            (StatusCode::SEE_OTHER, "/")
        );
        assert_eq!(units.read("a.service"), "# keep\n[X-Hearth]\nEnabled=no\n");
        let unit = fake.unit("a.service");
        assert_eq!((unit.state.is_active(), unit.enabled), (false, false));
        assert!(fake.reloads() >= 1);
    }

    #[tokio::test]
    async fn toggling_on_inserts_the_setting_and_enables_and_starts_the_unit() {
        let units = Units::new(&[("a.timer", "[X-Hearth]\nName=A\n")]);
        let fake = Fake::new([("a.timer", FakeUnit::stopped())]);
        let (status, _, _) = send(app(&units, &fake), post("a", "enabled=yes")).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(units.read("a.timer"), "[X-Hearth]\nEnabled=yes\nName=A\n");
        let unit = fake.unit("a.timer");
        assert_eq!((unit.state.is_active(), unit.enabled), (true, true));
    }

    #[tokio::test]
    async fn toggling_an_unknown_or_invalid_unit_is_not_found() {
        let units = Units::new(&[("bad.service", "[X-Hearth]\nWeb=yes\n")]);
        for id in ["missing", "bad"] {
            let (status, _, _) = send(app(&units, &Fake::default()), post(id, "enabled=no")).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{id}");
        }
        assert_eq!(units.read("bad.service"), "[X-Hearth]\nWeb=yes\n");
    }

    #[tokio::test]
    async fn a_setting_other_than_yes_or_no_is_rejected() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        let (status, _, _) = send(app(&units, &Fake::default()), post("a", "enabled=maybe")).await;
        assert!(status.is_client_error(), "{status}");
        assert_eq!(units.read("a.service"), "[X-Hearth]\n");
    }

    #[tokio::test]
    async fn a_manager_failure_is_a_server_error() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        let (status, _, _) = send(app(&units, &Fake::default()), post("a", "enabled=yes")).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }
}
