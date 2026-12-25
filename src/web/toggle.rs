use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

use super::status::row;
use super::{AppState, ServerError, blocking};
use crate::engine::edit::set_enabled;
use crate::engine::reconcile::reconcile;
use crate::engine::status::UnitStatus;
use crate::engine::systemd::Systemd;
use crate::engine::unit::Unit;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Toggle {
    enabled: bool,
}

/// Writes `Enabled=` into the file of the unit `id`, found in a fresh scan, then reloads the
/// manager, brings the unit to the setting, and answers the unit as `/api/units` lists it. The
/// edit drops the scan that requests share, so the next listing shows the new setting.
pub async fn toggle<S: Systemd>(
    State(state): State<AppState<S>>,
    Path(id): Path<String>,
    Json(toggle): Json<Toggle>,
) -> Result<Response, ServerError> {
    let registry = state.scans.fresh().await?;
    let Some(unit) = registry.find(&id) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let unit = Unit {
        enabled: toggle.enabled,
        ..unit.clone()
    };
    let (path, enabled) = (unit.path.clone(), unit.enabled);
    blocking(move || set_enabled(&path, enabled)).await?;
    state.scans.forget();
    state.systemd.daemon_reload().await?;
    reconcile(&*state.systemd, &unit).await?;
    let unit_state = state.systemd.state(&unit.systemd_name).await?;
    let status = UnitStatus {
        unit,
        state: unit_state,
    };
    Ok(Json(row(&state, status).await).into_response())
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{Request, header};

    use super::*;
    use crate::engine::systemd::fake::{Fake, FakeUnit};
    use crate::testing::Units;
    use crate::web::tests::{app, send};

    fn post(id: &str, content_type: &str, body: &'static str) -> Request<Body> {
        Request::post(format!("/api/units/{id}/enabled"))
            .header(header::ORIGIN, "http://hearth")
            .header(header::CONTENT_TYPE, content_type)
            .body(Body::from(body))
            .unwrap()
    }

    fn json(id: &str, body: &'static str) -> Request<Body> {
        post(id, "application/json", body)
    }

    #[tokio::test]
    async fn toggling_off_edits_the_file_stops_and_disables_the_unit_and_answers_its_row() {
        let units = Units::new(&[("a.service", "# keep\n[X-Hearth]\nEnabled=yes\n")]);
        let fake = Fake::new([("a.service", FakeUnit::running(3))]);
        let (status, _, body) = send(app(&units, &fake), json("a", r#"{"enabled":false}"#)).await;
        let row: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (
                status,
                &row["id"],
                &row["enabled"],
                &row["active_state"],
                &row["health"]
            ),
            (
                StatusCode::OK,
                &"a".into(),
                &false.into(),
                &"inactive".into(),
                &"inactive".into()
            )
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
        let (status, _, body) = send(app(&units, &fake), json("a", r#"{"enabled":true}"#)).await;
        let row: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (status, &row["enabled"], &row["health"]),
            (StatusCode::OK, &true.into(), &"active".into())
        );
        assert_eq!(units.read("a.timer"), "[X-Hearth]\nEnabled=yes\nName=A\n");
        let unit = fake.unit("a.timer");
        assert_eq!((unit.state.is_active(), unit.enabled), (true, true));
    }

    #[tokio::test]
    async fn toggling_an_unknown_or_invalid_unit_is_not_found() {
        let units = Units::new(&[("bad.service", "[X-Hearth]\nWeb=yes\n")]);
        for id in ["missing", "bad"] {
            let (status, _, _) = send(
                app(&units, &Fake::default()),
                json(id, r#"{"enabled":false}"#),
            )
            .await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{id}");
        }
        assert_eq!(units.read("bad.service"), "[X-Hearth]\nWeb=yes\n");
    }

    #[tokio::test]
    async fn a_body_other_than_a_json_setting_is_rejected() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        let cases = [
            (
                "application/x-www-form-urlencoded",
                "enabled=no",
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ),
            (
                "text/plain",
                r#"{"enabled":false}"#,
                StatusCode::UNSUPPORTED_MEDIA_TYPE,
            ),
            (
                "application/json",
                r#"{"enabled":"no"}"#,
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            ("application/json", "{}", StatusCode::UNPROCESSABLE_ENTITY),
            (
                "application/json",
                r#"{"enabled":false,"web":true}"#,
                StatusCode::UNPROCESSABLE_ENTITY,
            ),
            ("application/json", "{", StatusCode::BAD_REQUEST),
        ];
        for (content_type, body, expected) in cases {
            let (status, _, _) =
                send(app(&units, &Fake::default()), post("a", content_type, body)).await;
            assert_eq!(status, expected, "{content_type} {body}");
        }
        assert_eq!(units.read("a.service"), "[X-Hearth]\n");
    }

    #[tokio::test]
    async fn a_manager_failure_is_a_server_error() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        let (status, _, _) = send(
            app(&units, &Fake::default()),
            json("a", r#"{"enabled":true}"#),
        )
        .await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }
}
