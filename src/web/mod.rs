mod guard;
mod health;
mod page;
mod proxy;
mod status;
mod toggle;

use std::sync::Arc;

use axum::Router;
use axum::body::Body;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use tokio::net::TcpListener;

use crate::engine::config::Config;
use crate::engine::error::Error;
use crate::engine::systemd::Systemd;

/// The HTTP/1 client that health checks and the proxy reach units through.
type HttpClient = Client<HttpConnector, Body>;

/// What every handler reads.
struct AppState<S> {
    config: Arc<Config>,
    systemd: Arc<S>,
    client: HttpClient,
}

impl<S> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            config: Arc::clone(&self.config),
            systemd: Arc::clone(&self.systemd),
            client: self.client.clone(),
        }
    }
}

/// A failure that a handler reports as 500 Internal Server Error with the error and its causes.
struct ServerError(Error);

impl From<Error> for ServerError {
    fn from(error: Error) -> Self {
        Self(error)
    }
}

impl IntoResponse for ServerError {
    fn into_response(self) -> Response {
        (StatusCode::INTERNAL_SERVER_ERROR, self.0.report()).into_response()
    }
}

/// Binds the configured address and serves the dashboard and the proxy on it.
pub async fn serve(config: Config, systemd: impl Systemd) -> Result<(), Error> {
    let addr = config.listen;
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|source| Error::Bind { addr, source })?;
    eprintln!("hearth: listening on http://{addr}");
    axum::serve(listener, router(config, systemd))
        .await
        .map_err(Error::Serve)
}

/// Every route behind the Host check, with the Origin check in front of the toggle.
fn router<S: Systemd>(config: Config, systemd: S) -> Router {
    let state = AppState {
        config: Arc::new(config),
        systemd: Arc::new(systemd),
        client: Client::builder(TokioExecutor::new()).build_http(),
    };
    let toggle = post(toggle::toggle::<S>).route_layer(from_fn_with_state(
        Arc::clone(&state.config),
        guard::require_origin,
    ));
    Router::new()
        .route("/", get(status::dashboard::<S>))
        .route("/api/units", get(status::api::<S>))
        .route("/units/{id}/enabled", toggle)
        .route("/{id}", get(proxy::redirect))
        .route("/{id}/", any(proxy::forward::<S>))
        .route("/{id}/{*rest}", any(proxy::forward::<S>))
        .layer(from_fn_with_state(
            Arc::clone(&state.config),
            guard::require_host,
        ))
        .with_state(state)
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderMap, Request, header};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;
    use crate::engine::systemd::fake::Fake;
    use crate::testing::Units;

    pub fn app(units: &Units, fake: &Fake) -> Router {
        router(units.context.config.clone(), fake.clone())
    }

    /// Sends `request` with `Host: hearth` unless it sets a host, and returns the status, the
    /// headers, and the body.
    pub async fn send(app: Router, mut request: Request<Body>) -> (StatusCode, HeaderMap, String) {
        request
            .headers_mut()
            .entry(header::HOST)
            .or_insert(header::HeaderValue::from_static("hearth"));
        let response = app.oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        let bytes = body.collect().await.unwrap().to_bytes();
        (
            parts.status,
            parts.headers,
            String::from_utf8(bytes.to_vec()).unwrap(),
        )
    }

    pub fn get(uri: &str) -> Request<Body> {
        Request::get(uri).body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn serve_reports_an_address_in_use() {
        let taken = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let mut config = Units::new(&[]).context.config;
        config.listen = taken.local_addr().unwrap();
        assert!(matches!(
            serve(config, Fake::default()).await,
            Err(Error::Bind { .. })
        ));
    }
}
