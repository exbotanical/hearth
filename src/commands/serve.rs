use super::Context;
use crate::engine::error::Error;
use crate::engine::systemd::Systemd;
use crate::web;

/// Serves the dashboard and the proxy on the configured loopback address until the process ends.
pub async fn run(context: &Context, systemd: impl Systemd) -> Result<(), Error> {
    web::serve(context.config.clone(), systemd).await
}
