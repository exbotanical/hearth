use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode, Uri, header};
use axum::response::{Html, IntoResponse, Redirect, Response};

use super::{AppState, ServerError};
use crate::engine::systemd::Systemd;

/// The hop-by-hop headers of RFC 9110 §7.6.1, which apply to one connection only. Every
/// `Proxy-*` header and every header that `Connection` names is one as well.
const HOP_BY_HOP: [HeaderName; 5] = [
    header::CONNECTION,
    header::TE,
    header::TRAILER,
    header::TRANSFER_ENCODING,
    header::UPGRADE,
];
const KEEP_ALIVE: &str = "keep-alive";

/// Redirects `/<id>` to `/<id>/`, so that relative links in the unit's pages resolve below the
/// prefix.
pub async fn redirect(uri: Uri) -> Redirect {
    let query = uri
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    Redirect::permanent(&format!("{}/{query}", uri.path()))
}

/// Forwards `/<id>/<rest>` to `http://127.0.0.1:<port>/<rest>` of a unit with `Web=yes`,
/// streaming both bodies.
pub async fn forward<S: Systemd>(State(state): State<AppState<S>>, request: Request) -> Response {
    let path = request.uri().path().trim_start_matches('/');
    let (id, rest) = path.split_once('/').unwrap_or((path, ""));
    let registry = match state.scans.recent().await {
        Ok(registry) => registry,
        Err(error) => return ServerError(error).into_response(),
    };
    let Some((id, port)) = registry
        .find(id)
        .filter(|unit| unit.web)
        .and_then(|unit| Some((unit.id.clone(), unit.port?)))
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let query = request
        .uri()
        .query()
        .map(|query| format!("?{query}"))
        .unwrap_or_default();
    let Ok(upstream) = format!("http://127.0.0.1:{port}/{rest}{query}").parse::<Uri>() else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    let (mut parts, body) = request.into_parts();
    parts.uri = upstream;
    forwarded_headers(&mut parts.headers, &id);
    match state.client.request(Request::from_parts(parts, body)).await {
        Ok(response) => {
            let (mut parts, body) = response.into_parts();
            remove_hop_by_hop(&mut parts.headers);
            Response::from_parts(parts, Body::new(body))
        }
        Err(_) => (StatusCode::BAD_GATEWAY, Html(bad_gateway(&id))).into_response(),
    }
}

/// The page for a unit whose web interface does not accept connections. Ids are lowercase
/// letters, digits, and hyphens, so `id` needs no escaping.
fn bad_gateway(id: &str) -> String {
    format!(
        "<!doctype html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>502 Bad Gateway</title></head><body><main><h1>502 Bad Gateway</h1>\
         <p>The web interface of <code>{id}</code> does not accept connections.</p>\
         <p><a href=\"/\">Back to the units</a></p></main></body></html>\n"
    )
}

/// Removes the hop-by-hop headers and adds the `X-Forwarded-*` headers. The Host header stays as
/// the browser sent it, so that the unit builds links for the dashboard's host.
fn forwarded_headers(headers: &mut HeaderMap, id: &str) {
    remove_hop_by_hop(headers);
    if let Some(host) = headers.get(header::HOST).cloned() {
        headers.insert("x-forwarded-host", host);
    }
    if let Ok(prefix) = HeaderValue::try_from(format!("/{id}")) {
        headers.insert("x-forwarded-prefix", prefix);
    }
    headers.insert("x-forwarded-proto", HeaderValue::from_static("http"));
}

fn remove_hop_by_hop(headers: &mut HeaderMap) {
    let named: Vec<HeaderName> = headers
        .get_all(header::CONNECTION)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(','))
        .filter_map(|name| HeaderName::try_from(name.trim()).ok())
        .collect();
    let proxy: Vec<HeaderName> = headers
        .keys()
        .filter(|name| name.as_str().starts_with("proxy-"))
        .cloned()
        .collect();
    for name in named.into_iter().chain(proxy).chain(HOP_BY_HOP) {
        headers.remove(name);
    }
    headers.remove(KEEP_ALIVE);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::convert::Infallible;
    use std::net::SocketAddr;
    use std::time::Duration;

    use axum::Router;
    use axum::body::Bytes;
    use axum::http::Method;
    use axum::routing::{any, get};
    use http_body_util::{BodyExt, StreamBody};
    use hyper::body::Frame;
    use hyper_util::client::legacy::Client;
    use hyper_util::rt::TokioExecutor;
    use tokio::net::TcpListener;
    use tokio::sync::mpsc;

    use super::*;
    use crate::engine::systemd::fake::Fake;
    use crate::testing::Units;
    use crate::web::HttpClient;
    use crate::web::tests::{app, get as get_request, send};

    /// How long a test waits for a frame that streaming delivers at once.
    const FRAME_DEADLINE: Duration = Duration::from_secs(5);

    /// An upstream that answers `/sse` with the events sent on the returned channel, and every
    /// other request with JSON of its method, path, query, headers, and body.
    async fn upstream() -> (u16, mpsc::Sender<&'static str>) {
        let (sender, receiver) = mpsc::channel::<&'static str>(4);
        let receiver = std::sync::Arc::new(tokio::sync::Mutex::new(Some(receiver)));
        let sse = get(move || {
            let receiver = std::sync::Arc::clone(&receiver);
            async move {
                let receiver = receiver.lock().await.take().unwrap();
                let events = futures_util::stream::unfold(receiver, |mut receiver| async {
                    let event = receiver.recv().await?;
                    Some((
                        Ok::<_, Infallible>(Frame::data(Bytes::from(event))),
                        receiver,
                    ))
                });
                Response::builder()
                    .header(header::CONTENT_TYPE, "text/event-stream")
                    .header(header::CONNECTION, "keep-alive, x-upstream-hop")
                    .header("x-upstream-hop", "1")
                    .body(Body::new(StreamBody::new(events)))
                    .unwrap()
            }
        });
        let echo = any(|request: Request| async move {
            let (parts, body) = request.into_parts();
            let headers: BTreeMap<String, String> = parts
                .headers
                .iter()
                .map(|(name, value)| (name.to_string(), value.to_str().unwrap().to_owned()))
                .collect();
            let body = body.collect().await.unwrap().to_bytes();
            axum::Json(serde_json::json!({
                "method": parts.method.as_str(),
                "path": parts.uri.path(),
                "query": parts.uri.query(),
                "headers": headers,
                "body": String::from_utf8(body.to_vec()).unwrap(),
            }))
        });
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let app = Router::new().route("/sse", sse).fallback(echo);
        tokio::spawn(async move { axum::serve(listener, app).await });
        (port, sender)
    }

    /// Serves the dashboard on an ephemeral port, in front of units whose `web` unit proxies to
    /// `port`.
    async fn dashboard(port: u16) -> (Units, SocketAddr) {
        let units = Units::new(&[
            (
                "web.service",
                &format!("[X-Hearth]\nWeb=yes\n[Service]\nEnvironment=PORT={port}\n"),
            ),
            (
                "headless.service",
                &format!("[X-Hearth]\n[Service]\nEnvironment=PORT={port}\n"),
            ),
        ]);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = app(&units, &Fake::default());
        tokio::spawn(async move { axum::serve(listener, router).await });
        (units, addr)
    }

    fn client() -> HttpClient {
        Client::builder(TokioExecutor::new()).build_http()
    }

    fn request(method: Method, addr: SocketAddr, path: &str) -> axum::http::request::Builder {
        Request::builder()
            .method(method)
            .uri(format!("http://{addr}{path}"))
            .header(header::HOST, "hearth")
    }

    #[tokio::test]
    async fn the_proxy_strips_the_prefix_and_forwards_the_request() {
        let (port, _sender) = upstream().await;
        let (_units, addr) = dashboard(port).await;
        let request = request(Method::POST, addr, "/web/api/items?page=2&q=a%20b")
            .header(header::CONNECTION, "keep-alive, x-hop")
            .header("x-hop", "1")
            .header("keep-alive", "timeout=5")
            .header(header::PROXY_AUTHORIZATION, "Basic eA==")
            .header("x-end-to-end", "1")
            .body(Body::from("payload"))
            .unwrap();
        let response = client().request(request).await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let echo: serde_json::Value = serde_json::from_slice(&body).unwrap();
        let headers = &echo["headers"];
        assert_eq!(
            (
                &echo["method"],
                &echo["path"],
                &echo["query"],
                &echo["body"],
                &headers["host"],
                &headers["x-forwarded-prefix"],
                &headers["x-forwarded-host"],
                &headers["x-forwarded-proto"],
                &headers["x-end-to-end"],
            ),
            (
                &"POST".into(),
                &"/api/items".into(),
                &"page=2&q=a%20b".into(),
                &"payload".into(),
                &"hearth".into(),
                &"/web".into(),
                &"hearth".into(),
                &"http".into(),
                &"1".into(),
            )
        );
        for removed in ["x-hop", "keep-alive", "proxy-authorization"] {
            assert!(headers.get(removed).is_none(), "{removed}");
        }
    }

    #[tokio::test]
    async fn the_prefix_alone_forwards_the_root() {
        let (port, _sender) = upstream().await;
        let (_units, addr) = dashboard(port).await;
        let response = client()
            .request(
                request(Method::GET, addr, "/web/")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        let body = response.into_body().collect().await.unwrap().to_bytes();
        let echo: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(echo["path"], "/");
    }

    #[tokio::test]
    async fn server_sent_events_stream_while_the_upstream_is_open() {
        let (port, sender) = upstream().await;
        let (_units, addr) = dashboard(port).await;
        let response = client()
            .request(
                request(Method::GET, addr, "/web/sse")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert!(response.headers().get("x-upstream-hop").is_none());
        let mut body = response.into_body();
        for event in ["data: one\n\n", "data: two\n\n"] {
            sender.send(event).await.unwrap();
            let frame = tokio::time::timeout(FRAME_DEADLINE, body.frame())
                .await
                .unwrap()
                .unwrap()
                .unwrap();
            assert_eq!(frame.into_data().unwrap(), event);
        }
        drop(sender);
        assert!(body.frame().await.is_none());
    }

    #[tokio::test]
    async fn a_closed_upstream_is_a_bad_gateway() {
        let closed = TcpListener::bind("127.0.0.1:0")
            .await
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let (units, _addr) = dashboard(closed).await;
        let (status, _, body) = send(app(&units, &Fake::default()), get_request("/web/")).await;
        assert_eq!(status, StatusCode::BAD_GATEWAY);
        assert!(body.contains("<a href=\"/\">"), "{body}");
    }

    #[tokio::test]
    async fn the_bare_prefix_redirects_to_the_prefix_with_a_slash() {
        let units = Units::new(&[]);
        for (uri, location) in [("/web", "/web/"), ("/web?a=1", "/web/?a=1")] {
            let (status, headers, _) = send(app(&units, &Fake::default()), get_request(uri)).await;
            assert_eq!(
                (status, headers[header::LOCATION].to_str().unwrap()),
                (StatusCode::PERMANENT_REDIRECT, location),
                "{uri}"
            );
        }
    }

    #[tokio::test]
    async fn only_units_with_a_web_interface_are_proxied() {
        let (units, _addr) = dashboard(1).await;
        for uri in ["/missing/", "/headless/", "/api/x"] {
            let (status, _, _) = send(app(&units, &Fake::default()), get_request(uri)).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "{uri}");
        }
    }

    #[tokio::test]
    async fn an_invalid_pattern_is_a_server_error() {
        let (mut units, _addr) = dashboard(1).await;
        units.context.config.units = vec!["[".into()];
        let (status, _, _) = send(app(&units, &Fake::default()), get_request("/web/")).await;
        assert_eq!(status, StatusCode::INTERNAL_SERVER_ERROR);
    }

    #[test]
    fn hop_by_hop_headers_are_removed() {
        let mut headers = HeaderMap::new();
        for (name, value) in [
            ("connection", "close, x-listed"),
            ("connection", "x-second"),
            ("x-listed", "1"),
            ("x-second", "1"),
            ("keep-alive", "timeout=5"),
            ("proxy-authenticate", "Basic"),
            ("proxy-connection", "close"),
            ("te", "trailers"),
            ("trailer", "x-t"),
            ("transfer-encoding", "chunked"),
            ("upgrade", "websocket"),
            ("content-type", "text/plain"),
            ("x-kept", "1"),
        ] {
            headers.append(
                HeaderName::from_static(name),
                HeaderValue::from_static(value),
            );
        }
        remove_hop_by_hop(&mut headers);
        let mut kept: Vec<&str> = headers.keys().map(HeaderName::as_str).collect();
        kept.sort_unstable();
        assert_eq!(kept, ["content-type", "x-kept"]);
    }
}
