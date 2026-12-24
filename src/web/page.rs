use maud::{DOCTYPE, Html, display, html};

use super::status::{Dashboard, Row};

const STYLE: &str = "
:root { color-scheme: light dark; --fg: #1f2328; --bg: #ffffff; --muted: #59636e; --line: #d1d9e0;
  --good: #1a7f37; --bad: #cf222e; }
@media (prefers-color-scheme: dark) {
  :root { --fg: #e6edf3; --bg: #0d1117; --muted: #9198a1; --line: #3d444d; --good: #3fb950; --bad: #f85149; }
}
body { margin: 2rem; font: 15px/1.5 system-ui, sans-serif; color: var(--fg); background: var(--bg); }
table { border-collapse: collapse; width: 100%; }
th, td { padding: 0.4rem 0.6rem; border-bottom: 1px solid var(--line); text-align: left; vertical-align: top; }
th { color: var(--muted); font-weight: 600; }
a { color: inherit; }
.path { font-family: ui-monospace, monospace; font-size: 0.85em; color: var(--muted); }
.healthy, .active { color: var(--good); }
.failed, .unhealthy { color: var(--bad); }
.inactive { color: var(--muted); }
form { display: inline; margin-left: 0.5rem; }
";

/// The dashboard: one row per unit with its toggle, and the invalid units with their reasons.
pub fn dashboard(dashboard: &Dashboard) -> Html {
    document(
        "hearth",
        &html! {
            h1 { "Units" }
            @if dashboard.units.is_empty() {
                p { "No unit file has an [X-Hearth] section." }
            } @else {
                table {
                    thead {
                        tr {
                            @for heading in ["Name", "Id", "Path", "PID", "Port", "Web", "Health", "Enabled"] {
                                th scope="col" { (heading) }
                            }
                        }
                    }
                    tbody {
                        @for row in &dashboard.units { (unit_row(row)) }
                    }
                }
            }
            @if !dashboard.invalid.is_empty() {
                h2 { "Invalid units" }
                table {
                    thead { tr { th scope="col" { "Unit" } th scope="col" { "Path" } th scope="col" { "Reason" } } }
                    tbody {
                        @for invalid in &dashboard.invalid {
                            tr {
                                td { (invalid.unit) }
                                td.path { (display(invalid.path.display())) }
                                td.failed { (invalid.reason) }
                            }
                        }
                    }
                }
            }
        },
    )
}

/// The page for a unit whose web interface does not accept connections.
pub fn bad_gateway(id: &str) -> Html {
    document(
        "502 Bad Gateway",
        &html! {
            h1 { "502 Bad Gateway" }
            p { "The web interface of " code { (id) } " does not accept connections." }
            p { a href="/" { "Back to the units" } }
        },
    )
}

fn unit_row(row: &Row) -> Html {
    let unit = &row.status.unit;
    let state = &row.status.state;
    let health = row.health.as_str();
    let (setting, action, next) = if unit.enabled {
        ("yes", "Disable", "no")
    } else {
        ("no", "Enable", "yes")
    };
    html! {
        tr {
            td { (unit.name) }
            td { code { (unit.id) } }
            td.path { (display(unit.path.display())) }
            td { @if let Some(pid) = state.pid { (pid) } @else { "-" } }
            td { @if let Some(port) = unit.port { (port) } @else { "-" } }
            td { @if unit.web { a href={ "/" (unit.id) "/" } { "/" (unit.id) "/" } } @else { "-" } }
            td class=(health) { (health) }
            td {
                (setting)
                form method="post" action={ "/units/" (unit.id) "/enabled" } {
                    input type="hidden" name="enabled" value=(next);
                    button type="submit" aria-label={ (action) " " (unit.name) } { (action) }
                }
            }
        }
    }
}

fn document(title: &str, body: &Html) -> Html {
    html! {
        (DOCTYPE)
        html lang="en" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                meta http-equiv="refresh" content="10";
                title { (title) }
                style { (Html::from_already_escaped_const(STYLE)) }
            }
            body { main { (body) } }
        }
    }
}
