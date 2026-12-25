use axum::Json;
use axum::extract::State;
use futures_util::future::join_all;
use serde::Serialize;

use super::health::{Health, PROBE_TIMEOUT, evaluate};
use super::{AppState, ServerError};
use crate::engine::error::Error;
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

pub async fn api<S: Systemd>(
    State(state): State<AppState<S>>,
) -> Result<Json<Dashboard>, ServerError> {
    Ok(Json(collect(&state).await?))
}

/// Checks the health of a unit in its state.
pub async fn row<S: Systemd>(state: &AppState<S>, status: UnitStatus) -> Row {
    let health = evaluate(
        &state.client,
        &status.unit,
        &status.state,
        state.config.listen.port(),
        PROBE_TIMEOUT,
    )
    .await;
    Row { status, health }
}

/// Scans the units, then queries their states and checks their health concurrently.
async fn collect<S: Systemd>(state: &AppState<S>) -> Result<Dashboard, Error> {
    let registry = state.scans.recent().await?;
    let statuses = statuses(&*state.systemd, &registry).await?;
    let units = join_all(statuses.into_iter().map(|status| row(state, status))).await;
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
        let (status, _, _) = send(app(&units, &fake), get("/api/units")).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }
}
