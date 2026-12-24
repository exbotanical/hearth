use axum::Json;
use axum::extract::State;
use axum::response::Html;
use futures_util::future::join_all;
use serde::Serialize;

use super::health::{Health, PROBE_TIMEOUT, evaluate};
use super::{AppState, ServerError, page};
use crate::engine::error::Error;
use crate::engine::registry::Registry;
use crate::engine::status::{InvalidUnit, UnitStatus, statuses};
use crate::engine::systemd::Systemd;

/// Every unit with its state and health, and every invalid unit.
#[derive(Debug, Serialize)]
pub struct Dashboard {
    pub units: Vec<Row>,
    pub invalid: Vec<InvalidUnit>,
}

#[derive(Debug, Serialize)]
pub struct Row {
    #[serde(flatten)]
    pub status: UnitStatus,
    pub health: Health,
}

pub async fn dashboard<S: Systemd>(
    State(state): State<AppState<S>>,
) -> Result<Html<String>, ServerError> {
    let dashboard = collect(&state).await?;
    Ok(Html(page::dashboard(&dashboard).into_string()))
}

pub async fn api<S: Systemd>(
    State(state): State<AppState<S>>,
) -> Result<Json<Dashboard>, ServerError> {
    Ok(Json(collect(&state).await?))
}

/// Scans the units, then queries their states and checks their health concurrently.
async fn collect<S: Systemd>(state: &AppState<S>) -> Result<Dashboard, Error> {
    let registry = Registry::scan(&state.config.units)?;
    let statuses = statuses(&*state.systemd, &registry).await?;
    let units = join_all(statuses.into_iter().map(|status| async {
        let health = evaluate(
            &state.client,
            &status.unit,
            &status.state,
            state.config.listen.port(),
            PROBE_TIMEOUT,
        )
        .await;
        Row { status, health }
    }))
    .await;
    Ok(Dashboard {
        units,
        invalid: registry.invalid.iter().map(InvalidUnit::from).collect(),
    })
}

#[cfg(test)]
mod tests {
    use axum::http::StatusCode;

    use crate::engine::systemd::fake::{Fake, FakeUnit};
    use crate::testing::Units;
    use crate::web::tests::{app, get, send};

    fn fixture() -> (Units, Fake) {
        let units = Units::new(&[
            (
                "web.service",
                "[X-Hearth]\nId=web-id\nName=Web <app>\nWeb=yes\n[Service]\nEnvironment=PORT=8338\n",
            ),
            ("tick.timer", "[X-Hearth]\nEnabled=no\n"),
            ("bad.service", "[X-Hearth]\nHealth=nope\n"),
        ]);
        let fake = Fake::new([("web.service", FakeUnit::running(42))]);
        (units, fake)
    }

    #[tokio::test]
    async fn the_dashboard_lists_every_unit_with_its_toggle() {
        let (units, fake) = fixture();
        let (status, _, body) = send(app(&units, &fake), get("/")).await;
        assert_eq!(status, StatusCode::OK);
        for expected in [
            "<meta http-equiv=\"refresh\" content=\"10\">",
            "Web &lt;app&gt;",
            "<a href=\"/web-id/\">",
            "<form method=\"post\" action=\"/units/web-id/enabled\">",
            "<input type=\"hidden\" name=\"enabled\" value=\"no\">",
            "<form method=\"post\" action=\"/units/tick/enabled\">",
            "<input type=\"hidden\" name=\"enabled\" value=\"yes\">",
            "bad.service",
        ] {
            assert!(body.contains(expected), "{expected}\n{body}");
        }
        assert!(!body.contains("/units/bad/enabled"));
    }

    #[tokio::test]
    async fn the_api_returns_the_dashboard_as_json() {
        let (units, fake) = fixture();
        let (status, _, body) = send(app(&units, &fake), get("/api/units")).await;
        let json: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            (
                &json["units"][0]["id"],
                &json["units"][0]["health"],
                &json["units"][1]["id"],
                &json["units"][1]["pid"],
                &json["units"][1]["health"],
                &json["invalid"][0]["unit"],
            ),
            (
                &"tick".into(),
                &"inactive".into(),
                &"web-id".into(),
                &42.into(),
                &"active".into(),
                &"bad.service".into(),
            )
        );
    }

    #[tokio::test]
    async fn an_invalid_pattern_is_a_server_error() {
        let (mut units, fake) = fixture();
        units.context.config.units = vec!["[".into()];
        for uri in ["/", "/api/units"] {
            let (status, _, _) = send(app(&units, &fake), get(uri)).await;
            assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR, "{uri}");
        }
    }
}
