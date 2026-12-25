mod assets;
mod guard;
mod health;
mod proxy;
mod scans;
mod status;
mod toggle;

use std::future::{Future, IntoFuture};
use std::sync::Arc;
use std::time::Duration;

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
use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;

use self::scans::Scans;

use crate::engine::config::Config;
use crate::engine::error::Error;
use crate::engine::systemd::Systemd;

/// How long requests reuse a scan of the unit files before the next request scans them again.
const SCAN_FRESH_FOR: Duration = Duration::from_secs(2);

/// How long a stopping server waits for its open connections, such as the event streams it
/// proxies, to end before it exits.
const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

/// The HTTP/1 client that health checks and the proxy reach units through.
type HttpClient = Client<HttpConnector, Body>;

/// What every handler reads.
struct AppState<S> {
    config: Arc<Config>,
    systemd: Arc<S>,
    client: HttpClient,
    scans: Arc<Scans>,
}

impl<S> Clone for AppState<S> {
    fn clone(&self) -> Self {
        Self {
            config: Arc::clone(&self.config),
            systemd: Arc::clone(&self.systemd),
            client: self.client.clone(),
            scans: Arc::clone(&self.scans),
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

/// Binds the configured address and serves the dashboard and the proxy on it until SIGTERM, which
/// systemd sends to stop a unit, or SIGINT.
pub async fn serve(config: Config, systemd: impl Systemd) -> Result<(), Error> {
    let mut terminate = signal(SignalKind::terminate()).map_err(Error::Signal)?;
    let mut interrupt = signal(SignalKind::interrupt()).map_err(Error::Signal)?;
    let addr = config.listen;
    let listener = TcpListener::bind(addr)
        .await
        .map_err(|source| Error::Bind { addr, source })?;
    eprintln!("hearth: listening on http://{addr}");
    let stop = async move {
        tokio::select! {
            _ = terminate.recv() => {}
            _ = interrupt.recv() => {}
        }
    };
    serve_until(listener, router(config, systemd), stop, SHUTDOWN_GRACE).await
}

/// Serves `app` until `stop` completes, then accepts no connection and waits up to `grace` for
/// the open ones to end.
async fn serve_until(
    listener: TcpListener,
    app: Router,
    stop: impl Future<Output = ()> + Send + 'static,
    grace: Duration,
) -> Result<(), Error> {
    let (stopping, mut stopped) = watch::channel(false);
    let server = axum::serve(listener, app).with_graceful_shutdown(async move {
        stopped.wait_for(|stopping| *stopping).await.ok();
    });
    let deadline = async move {
        stop.await;
        stopping.send_replace(true);
        tokio::time::sleep(grace).await;
    };
    tokio::select! {
        result = server.into_future() => result.map_err(Error::Serve),
        () = deadline => Ok(()),
    }
}

/// Runs file work, such as a scan of the unit files or an edit of one, on the blocking pool, off
/// the threads that serve requests.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|join| Error::Task(join.to_string()))?
}

/// Every route behind the Host check, with the Origin check in front of the toggle. The front
/// end's files have static routes, which take precedence over the proxy's `/{id}` routes.
fn router<S: Systemd>(config: Config, systemd: S) -> Router {
    let state = AppState {
        scans: Arc::new(Scans::new(config.units.clone(), SCAN_FRESH_FOR)),
        config: Arc::new(config),
        systemd: Arc::new(systemd),
        client: Client::builder(TokioExecutor::new()).build_http(),
    };
    let toggle = post(toggle::toggle::<S>).route_layer(from_fn_with_state(
        Arc::clone(&state.config),
        guard::require_origin,
    ));
    let files = assets::top_level_files().fold(Router::new(), |files, name| {
        files.route(&format!("/{name}"), get(assets::file_at))
    });
    files
        .route("/", get(assets::index))
        .route(
            &format!("/{}/{{*path}}", assets::HASHED),
            get(assets::file_at),
        )
        .route("/api/units", get(status::api::<S>))
        .route("/api/units/{id}/enabled", toggle)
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

    /// A server on an ephemeral port whose `/stream` response never ends, and the sender that stops it.
    async fn stoppable(
        grace: Duration,
    ) -> (
        std::net::SocketAddr,
        tokio::sync::oneshot::Sender<()>,
        tokio::task::JoinHandle<Result<(), Error>>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let endless = || async {
            Body::from_stream(futures_util::stream::pending::<
                Result<Vec<u8>, std::io::Error>,
            >())
        };
        let app = Router::new().route("/stream", axum::routing::get(endless));
        let (stop, stopped) = tokio::sync::oneshot::channel();
        let server = tokio::spawn(serve_until(
            listener,
            app,
            async move {
                stopped.await.ok();
            },
            grace,
        ));
        (addr, stop, server)
    }

    #[tokio::test]
    async fn a_stopped_server_without_open_connections_returns_at_once() {
        let (_, stop, server) = stoppable(Duration::from_secs(60)).await;
        stop.send(()).unwrap();
        let result = tokio::time::timeout(Duration::from_secs(10), server).await;
        assert!(matches!(result, Ok(Ok(Ok(())))));
    }

    #[tokio::test]
    async fn a_stopped_server_ends_an_open_stream_after_the_grace_period() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (addr, stop, server) = stoppable(Duration::from_millis(50)).await;
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(b"GET /stream HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        let mut head = [0; 12];
        stream.read_exact(&mut head).await.unwrap();
        assert_eq!(&head, b"HTTP/1.1 200");
        stop.send(()).unwrap();
        let result = tokio::time::timeout(Duration::from_secs(10), server).await;
        assert!(matches!(result, Ok(Ok(Ok(())))));
    }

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
