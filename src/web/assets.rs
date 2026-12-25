use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};
use rust_embed::Embed;

/// The build of the dashboard's front end, `web/dist`.
#[derive(Embed)]
#[folder = "web/dist/"]
struct Build;

const INDEX: &str = "index.html";

/// The directory of the build's content-hashed files, whose content never changes at one path.
pub const HASHED: &str = "assets";

const IMMUTABLE: HeaderValue = HeaderValue::from_static("public, max-age=31536000, immutable");
const REVALIDATE: HeaderValue = HeaderValue::from_static("no-cache");

/// Serves the front end's `index.html`.
pub async fn index() -> Response {
    file(INDEX)
}

/// Serves the file of the build at the request's path.
pub async fn file_at(uri: Uri) -> Response {
    file(uri.path().trim_start_matches('/'))
}

/// The files at the top of the build other than `index.html`, such as the icons, each of which
/// needs its own route in front of the proxy's `/{id}`.
pub fn top_level_files() -> impl Iterator<Item = String> {
    Build::iter()
        .filter(|path| !path.contains('/') && path != INDEX)
        .map(String::from)
}

fn file(path: &str) -> Response {
    let Some(file) = Build::get(path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let Ok(content_type) = HeaderValue::from_str(file.metadata.mimetype()) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    let cache = if path.starts_with(&format!("{HASHED}/")) {
        IMMUTABLE
    } else {
        REVALIDATE
    };
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, cache),
        ],
        file.data,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use axum::body::{Body, Bytes};
    use axum::http::{HeaderMap, Request, StatusCode};
    use http_body_util::BodyExt;
    use tower::ServiceExt;

    use super::*;
    use crate::engine::error::Error;
    use crate::engine::ini::Document;
    use crate::engine::systemd::fake::Fake;
    use crate::engine::unit::Unit;
    use crate::testing::Units;
    use crate::web::tests::app;

    /// The path of the first file in the build's hashed directory with the extension `extension`.
    fn hashed(extension: &str) -> String {
        Build::iter()
            .find(|path| path.starts_with(&format!("{HASHED}/")) && path.ends_with(extension))
            .map(|path| format!("/{path}"))
            .unwrap()
    }

    /// Sends a GET of `uri` for the host `hearth`, and returns the status, the headers, and the body.
    async fn get(units: &Units, uri: &str) -> (StatusCode, HeaderMap, Bytes) {
        let request = Request::get(uri)
            .header(header::HOST, "hearth")
            .body(Body::empty())
            .unwrap();
        let response = app(units, &Fake::default()).oneshot(request).await.unwrap();
        let (parts, body) = response.into_parts();
        (
            parts.status,
            parts.headers,
            body.collect().await.unwrap().to_bytes(),
        )
    }

    /// Units whose scan fails, so that a request the proxy handles answers 500.
    fn unscannable() -> Units {
        let mut units = Units::new(&[]);
        units.context.config.units = vec!["[".into()];
        units
    }

    #[tokio::test]
    async fn files_of_the_build_are_served_with_their_type_and_caching_without_the_proxy() {
        let units = unscannable();
        let cases = [
            ("/".to_owned(), "text/html", "no-cache"),
            ("/favicon.svg".to_owned(), "image/svg+xml", "no-cache"),
            ("/favicon.ico".to_owned(), "image/x-icon", "no-cache"),
            ("/apple-touch-icon.png".to_owned(), "image/png", "no-cache"),
            (
                hashed(".js"),
                "text/javascript",
                "public, max-age=31536000, immutable",
            ),
            (
                hashed(".css"),
                "text/css",
                "public, max-age=31536000, immutable",
            ),
        ];
        for (uri, content_type, cache) in cases {
            let (status, headers, body) = get(&units, &uri).await;
            let path = uri.strip_prefix('/').filter(|path| !path.is_empty());
            let file = Build::get(path.unwrap_or(INDEX)).unwrap();
            assert_eq!(
                (
                    status,
                    headers[header::CONTENT_TYPE].to_str().unwrap(),
                    headers[header::CACHE_CONTROL].to_str().unwrap(),
                    body,
                ),
                (
                    StatusCode::OK,
                    content_type,
                    cache,
                    Bytes::from(file.data.into_owned())
                ),
                "{uri}"
            );
        }
    }

    #[tokio::test]
    async fn a_missing_hashed_file_is_not_found_rather_than_proxied() {
        let units = unscannable();
        let (status, _, _) = get(&units, "/assets/missing-0000.js").await;
        assert_eq!(status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn no_unit_id_can_shadow_a_top_level_name_of_the_build() {
        let names: BTreeSet<String> = Build::iter()
            .map(|path| path.split('/').next().unwrap_or_default().to_owned())
            .collect();
        assert!(names.contains(HASHED), "{names:?}");
        for name in names {
            let document = Document::parse(&format!("[X-Hearth]\nId={name}\n")).unwrap();
            let unit = Unit::from_document("a.service", "/a.service".into(), &document);
            assert!(
                matches!(
                    unit,
                    Some(Err(Error::InvalidId { .. } | Error::ReservedId { .. }))
                ),
                "{name}"
            );
        }
    }
}
