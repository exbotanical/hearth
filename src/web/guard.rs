//! The checks that keep other sites from driving the dashboard through a browser: a Host check
//! against DNS rebinding, and an Origin check against cross-site form posts.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::engine::config::Config;

/// Answers 421 Misdirected Request unless the Host header names the configured host,
/// `localhost`, or `127.0.0.1`, with or without the listen port.
pub async fn require_host(
    State(config): State<Arc<Config>>,
    request: Request,
    next: Next,
) -> Response {
    if header_in(request.headers(), header::HOST, &allowed_hosts(&config)) {
        next.run(request).await
    } else {
        StatusCode::MISDIRECTED_REQUEST.into_response()
    }
}

/// Answers 403 Forbidden unless the Origin header is the dashboard's own origin.
pub async fn require_origin(
    State(config): State<Arc<Config>>,
    request: Request,
    next: Next,
) -> Response {
    if header_in(request.headers(), header::ORIGIN, &allowed_origins(&config)) {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}

fn allowed_hosts(config: &Config) -> Vec<String> {
    let port = config.listen.port();
    [config.host.as_str(), "localhost", "127.0.0.1"]
        .into_iter()
        .flat_map(|name| [name.to_owned(), format!("{name}:{port}")])
        .collect()
}

fn allowed_origins(config: &Config) -> [String; 3] {
    let port = config.listen.port();
    [
        format!("http://{}", config.host),
        format!("http://localhost:{port}"),
        format!("http://127.0.0.1:{port}"),
    ]
}

/// Whether `headers` has exactly one `name` header, equal to one of `allowed` ignoring ASCII case.
fn header_in(headers: &HeaderMap, name: HeaderName, allowed: &[String]) -> bool {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(value), None) => value.to_str().is_ok_and(|value| {
            allowed
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(value))
        }),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use axum::body::Body;
    use axum::http::{HeaderValue, Request};

    use super::*;
    use crate::engine::systemd::fake::Fake;
    use crate::testing::Units;
    use crate::web::tests::{app, get, send};

    fn headers(name: &HeaderName, values: &[&str]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for value in values {
            headers.append(name, HeaderValue::from_str(value).unwrap());
        }
        headers
    }

    #[test]
    fn hosts_are_the_configured_host_localhost_and_127_0_0_1() {
        let config = Units::new(&[]).context.config;
        let cases = [
            (&["hearth"][..], true),
            (&["HEARTH:8340"], true),
            (&["localhost"], true),
            (&["localhost:8340"], true),
            (&["127.0.0.1:8340"], true),
            (&["127.0.0.1:8341"], false),
            (&["evil.example"], false),
            (&["hearth.evil.example"], false),
            (&["[::1]:8340"], false),
            (&[], false),
            (&["hearth", "hearth"], false),
        ];
        for (values, expected) in cases {
            assert_eq!(
                header_in(
                    &headers(&header::HOST, values),
                    header::HOST,
                    &allowed_hosts(&config)
                ),
                expected,
                "{values:?}"
            );
        }
    }

    #[test]
    fn origins_are_the_dashboard_origins() {
        let config = Units::new(&[]).context.config;
        let cases = [
            ("http://hearth", true),
            ("http://localhost:8340", true),
            ("http://127.0.0.1:8340", true),
            ("http://hearth:8340", false),
            ("http://localhost", false),
            ("https://hearth", false),
            ("http://evil.example", false),
            ("null", false),
        ];
        for (origin, expected) in cases {
            assert_eq!(
                header_in(
                    &headers(&header::ORIGIN, &[origin]),
                    header::ORIGIN,
                    &allowed_origins(&config)
                ),
                expected,
                "{origin}"
            );
        }
    }

    #[tokio::test]
    async fn a_request_for_another_host_is_misdirected() {
        let units = Units::new(&[]);
        let mut request = get("/");
        request
            .headers_mut()
            .insert(header::HOST, HeaderValue::from_static("evil.example"));
        let (status, _, _) = send(app(&units, &Fake::default()), request).await;
        assert_eq!(status, StatusCode::MISDIRECTED_REQUEST);
    }

    #[tokio::test]
    async fn a_toggle_without_the_dashboard_origin_is_forbidden() {
        let units = Units::new(&[("a.service", "[X-Hearth]\n")]);
        for origin in [None, Some("http://evil.example")] {
            let mut request = Request::post("/units/a/enabled")
                .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
            if let Some(origin) = origin {
                request = request.header(header::ORIGIN, origin);
            }
            let request = request.body(Body::from("enabled=no")).unwrap();
            let (status, _, _) = send(app(&units, &Fake::default()), request).await;
            assert_eq!(status, StatusCode::FORBIDDEN, "{origin:?}");
            assert_eq!(units.read("a.service"), "[X-Hearth]\n");
        }
    }
}
