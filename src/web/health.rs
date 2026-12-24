use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use serde::Serialize;

use super::HttpClient;
use crate::engine::systemd::UnitState;
use crate::engine::unit::Unit;

/// How long a health check waits for a response.
pub const PROBE_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Failed,
    Inactive,
    /// Running, without a health check.
    Active,
    Healthy,
    Unhealthy,
}

impl Health {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Failed => "failed",
            Self::Inactive => "inactive",
            Self::Active => "active",
            Self::Healthy => "healthy",
            Self::Unhealthy => "unhealthy",
        }
    }
}

/// Evaluates a unit's health from its state and, for a running unit with `Health=`, from a GET
/// of that path on its port: a 2xx response within `timeout` is healthy. A unit on `own_port`,
/// the port this server listens on, is not probed, because answering the probe checks the
/// health of every unit again, which would probe it again without end.
pub async fn evaluate(
    client: &HttpClient,
    unit: &Unit,
    state: &UnitState,
    own_port: u16,
    timeout: Duration,
) -> Health {
    match state.active_state.as_str() {
        "failed" => Health::Failed,
        "active" | "reloading" | "refreshing" => match (&unit.health_path, unit.port) {
            (Some(path), Some(port)) if port != own_port => {
                probe(client, port, path, timeout).await
            }
            _ => Health::Active,
        },
        _ => Health::Inactive,
    }
}

async fn probe(client: &HttpClient, port: u16, path: &str, timeout: Duration) -> Health {
    let Ok(request) = Request::get(format!("http://127.0.0.1:{port}{path}")).body(Body::empty())
    else {
        return Health::Unhealthy;
    };
    match tokio::time::timeout(timeout, client.request(request)).await {
        Ok(Ok(response)) if response.status().is_success() => Health::Healthy,
        _ => Health::Unhealthy,
    }
}

#[cfg(test)]
mod tests {
    use axum::Router;
    use axum::http::StatusCode;
    use axum::routing::get;
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;
    use tokio::net::TcpListener;

    use super::*;
    use crate::engine::systemd::fake::state;

    fn client() -> HttpClient {
        Client::builder(TokioExecutor::new()).build_http()
    }

    fn unit(port: Option<u16>, health_path: Option<&str>) -> Unit {
        Unit {
            id: "a".into(),
            name: "a".into(),
            systemd_name: "a.service".into(),
            path: "/a.service".into(),
            web: false,
            port,
            health_path: health_path.map(Into::into),
            enabled: true,
        }
    }

    /// Serves `/ok` with 200 and `/broken` with 503 on an ephemeral port.
    async fn upstream() -> u16 {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = Router::new()
            .route("/ok", get(|| async { "ok" }))
            .route("/broken", get(|| async { StatusCode::SERVICE_UNAVAILABLE }));
        tokio::spawn(async move { axum::serve(listener, app).await });
        port
    }

    #[tokio::test]
    async fn health_follows_the_state_and_the_check() {
        let port = upstream().await;
        let closed = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let active = state("active", "running", Some(1));
        let cases = [
            (
                state("failed", "failed", None),
                unit(Some(port), Some("/ok")),
                Health::Failed,
            ),
            (
                state("inactive", "dead", None),
                unit(Some(port), Some("/ok")),
                Health::Inactive,
            ),
            (
                state("activating", "start", None),
                unit(None, None),
                Health::Inactive,
            ),
            (active.clone(), unit(None, None), Health::Active),
            (
                state("reloading", "reload", Some(1)),
                unit(Some(port), None),
                Health::Active,
            ),
            (
                active.clone(),
                unit(Some(port), Some("/ok")),
                Health::Healthy,
            ),
            (
                active.clone(),
                unit(Some(port), Some("/broken")),
                Health::Unhealthy,
            ),
            (
                active.clone(),
                unit(Some(port), Some("/missing")),
                Health::Unhealthy,
            ),
            (
                active.clone(),
                unit(Some(closed), Some("/ok")),
                Health::Unhealthy,
            ),
            (
                active.clone(),
                unit(Some(port), Some("/a b")),
                Health::Unhealthy,
            ),
        ];
        for (state, unit, expected) in cases {
            assert_eq!(
                evaluate(&client(), &unit, &state, 0, PROBE_TIMEOUT).await,
                expected,
                "{state:?} {unit:?}"
            );
        }
    }

    #[tokio::test]
    async fn a_unit_on_the_servers_own_port_is_not_probed() {
        let port = upstream().await;
        let broken = unit(Some(port), Some("/broken"));
        let active = state("active", "running", Some(1));
        assert_eq!(
            evaluate(&client(), &broken, &active, port, PROBE_TIMEOUT).await,
            Health::Active
        );
    }

    #[tokio::test]
    async fn a_check_without_a_response_in_time_is_unhealthy() {
        let silent = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = silent.local_addr().unwrap().port();
        let health = evaluate(
            &client(),
            &unit(Some(port), Some("/ok")),
            &state("active", "running", Some(1)),
            0,
            Duration::from_millis(50),
        )
        .await;
        drop(silent);
        assert_eq!(health, Health::Unhealthy);
    }

    #[test]
    fn health_names_match_their_json() {
        for health in [
            Health::Failed,
            Health::Inactive,
            Health::Active,
            Health::Healthy,
            Health::Unhealthy,
        ] {
            assert_eq!(serde_json::to_value(health).unwrap(), health.as_str());
        }
    }
}
