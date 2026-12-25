# hearth

`hearth` manages the systemd user units that opt in through an `[X-Hearth]` section. It brings
each unit to the `Enabled=` setting in its file, and serves a dashboard that lists the units
with their state and health, toggles them, and reverse-proxies each unit's web interface under
`/<id>/`. systemd ignores sections whose names start with `X-` (systemd.unit(5)), so the
section does not change how systemd runs a unit.

## Install

Prerequisites: a systemd user manager reachable on the session bus.

Each [release](https://github.com/exbotanical/hearth/releases) has a static x86_64 Linux binary,
`hearth-<tag>-x86_64-unknown-linux-musl.tar.gz`, with its SHA-256 checksum. To build from source,
build the dashboard first, because the binary embeds it; this needs Rust 1.99 or later and
Node.js at the version in `web/.nvmrc`:

```bash
npm --prefix web ci
npm --prefix web run build
cargo install --locked --path .
```

## Usage

```text
hearth list [--json]    Prints each unit: id, name, path, state, PID, port, and Enabled=
hearth apply            Enables and starts each unit set to Enabled=yes, and stops and
                        disables each unit set to Enabled=no; prints one line per change
hearth serve            Serves the dashboard on the listen address until SIGTERM or SIGINT
```

Every command reads `hearth/config.toml` in `$XDG_CONFIG_HOME` (default `~/.config`), or the
file that `--config PATH` names. A missing default file means the defaults. Invalid units are
printed to standard error and left alone. Errors exit with status 1, and usage errors with
status 2.

## Configuration

```toml
listen = "127.0.0.1:8340"   # must be a loopback address
host = "hearth"             # the host name a proxy on port 80 serves the dashboard at
units = [                   # glob patterns; a leading ~ is the home directory
  "~/.config/systemd/user/*.service",
  "~/.config/systemd/user/*.timer",
]
```

Unknown keys are errors, and so is a `listen` address that is not a loopback address, because
the dashboard starts and stops services and has no authentication.

## Unit files

A unit opts in with an `[X-Hearth]` section. Masked units, which are links to `/dev/null`, are
left out, and a unit that is a symbolic link resolves to the file it points to, which is the
path that `list` prints and the file that the dashboard edits.

```ini
[Unit]
Description=Notes

[X-Hearth]
Id=notes
Web=yes
Health=/health

[Service]
Environment=PORT=8338
ExecStart=/usr/bin/notes --port ${PORT}

[Install]
WantedBy=default.target
```

| Key       | Value                                                    | Default                                 |
| --------- | -------------------------------------------------------- | --------------------------------------- |
| `Id`      | `[a-z0-9][a-z0-9-]*`, the route `/<id>/`                 | the file name without its extension     |
| `Name`    | the name the dashboard shows                             | `Description=` in `[Unit]`, else the id |
| `Web`     | `yes` to proxy `/<id>/` to the unit's port, or `no`      | `no`                                    |
| `Health`  | a path starting with `/` that answers 2xx when healthy   | none                                    |
| `Enabled` | `yes` or `no`                                            | `yes`                                   |

The port is the last `PORT=` in the `Environment=` lines of `[Service]`; `Web=yes` and `Health=`
require one, and a `.timer` has none. The ids `api` and `assets` are reserved. `Web` and `Enabled` take the booleans that systemd
accepts, in any case: `1`, `yes`, `y`, `true`, `t`, and `on`, or `0`, `no`, `n`, `false`, `f`,
and `off`. A key outside the table, such as a misspelled `Enabled=`, makes the section invalid.
A unit with an invalid section, or whose id another unit shares, is reported with the reason and
never acted on.

## Dashboard

The dashboard at `/` shows a card per unit with its name, id, health, PID, port, and unit file,
an Open link to `/<id>/` for a `Web=yes` unit, and an Enabled switch. Invalid units are listed
below the cards with their paths and reasons. The page asks for `/api/units` every 5 seconds
while it is visible, and at once when it becomes visible again or after a toggle; a failed
request shows a banner above the last units it received. The appearance is the system's colour
scheme, or light or dark as chosen in the header, which the browser stores in `localStorage`.

| Route                          | Response                                                       |
| ------------------------------ | -------------------------------------------------------------- |
| `GET /`                        | The dashboard                                                  |
| `GET /api/units`               | The units and the invalid units as JSON                        |
| `POST /api/units/<id>/enabled` | Sets `Enabled=`, and answers the unit as `/api/units` lists it |
| `GET /<id>`                    | 308 to `/<id>/`                                                |
| `/<id>/<path>`                 | The unit's `http://127.0.0.1:<port>/<path>`, for `Web=yes`     |

The dashboard's scripts and styles are served from `/assets/` with a year of caching, because
their file names contain a hash of their content; the page and the icons are revalidated on
each load.

A toggle takes the body `{"enabled": true}` or `{"enabled": false}` with
`Content-Type: application/json`:

```bash
curl --header 'Origin: http://hearth' --header 'Content-Type: application/json' \
  --data '{"enabled": false}' http://hearth/api/units/notes/enabled
```

It rewrites only the `Enabled=` line of the unit file, in one rename that keeps the file's mode,
then reloads the manager and enables and starts the unit, or stops and disables it. An unknown
id answers 404, another content type 415, a body that is not JSON 400, and JSON other than
`enabled` with a boolean 422.

The listing and the proxy reuse a scan of the unit files for 2 seconds, so a unit file added
or changed in that time shows in the listing after it; a toggle scans again. On SIGTERM,
which systemd sends to stop the unit, or SIGINT, `serve` accepts no connection and exits once the
open ones end, or after 5 seconds, which ends the event streams it proxies.

Health is `failed` or `inactive` from the unit's state; a running unit is `healthy` or
`unhealthy` from a GET of its `Health=` path with a 2 second timeout, and `active` without one.

The proxy keeps the browser's Host header, removes hop-by-hop headers, sets
`X-Forwarded-Prefix: /<id>`, `X-Forwarded-Host`, and `X-Forwarded-Proto`, and streams both
bodies, so Server-Sent Events arrive as the unit sends them. A unit that does not accept
connections answers 502.

Requests whose Host header is not `host`, `localhost`, or `127.0.0.1`, with or without the
listen port, answer 421. A toggle without an Origin header of `http://<host>`,
`http://localhost:<port>`, or `http://127.0.0.1:<port>` answers 403, which keeps other sites
from toggling units through a browser.

## Development

Prerequisites: Node.js at the version in `web/.nvmrc`, and Docker for `e2e.bash`.

```bash
scripts/check.bash
scripts/e2e.bash
```

`check.bash` type-checks, lints, and format-checks the dashboard in `web/`, runs its unit tests
with Vitest, failing below 90% line coverage, and builds it into `web/dist`. It then checks the lock file, formatting, and lints, and runs the
tests with [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov), failing below 90% line
coverage. `e2e.bash` builds the static binary and an Ubuntu image that runs systemd, and checks
every command against a test user's manager in a privileged Docker container.

The binary embeds `web/dist`, which the repository does not track, so build the dashboard before
`cargo build` or `cargo test`:

```bash
npm --prefix web ci
npm --prefix web run dev        # Vite on http://127.0.0.1:5173, proxying /api to hearth serve
npm --prefix web test           # Vitest with coverage
npm --prefix web run test:e2e   # builds, then runs Playwright against vite preview
npm --prefix web run build      # writes web/dist
```

The Playwright suite answers the API through `page.route`, so it needs no running `hearth`;
`npx --prefix web playwright install chromium` installs its browser.
