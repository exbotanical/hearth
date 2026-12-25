#!/usr/bin/env bash
#desc           :Builds the static binary into an image that runs systemd, and checks every command
#                against the user manager of a test user.
#===============================================================================

set -euo pipefail

readonly TARGET=x86_64-unknown-linux-musl
readonly IMAGE=hearth-e2e
readonly TIMEOUT_SECONDS=60
readonly RUNTIME_DIR=/run/user/1001
readonly DASHBOARD=http://127.0.0.1:8340
readonly JSON='Content-Type: application/json'

container=""
context=""

die() {
  printf 'e2e: %s\n' "$@" >&2
  exit 1
}

cleanup() {
  if [[ -n "$container" ]]; then
    docker rm --force "$container" > /dev/null
  fi
  if [[ -n "$context" && -d "$context" ]]; then
    rm -rf -- "$context"
  fi
}

# Runs a command in the container as the test user, with the user's manager and bus.
as_tester() {
  docker exec --user tester --workdir /home/tester \
    --env HOME=/home/tester \
    --env XDG_RUNTIME_DIR="$RUNTIME_DIR" \
    --env DBUS_SESSION_BUS_ADDRESS="unix:path=$RUNTIME_DIR/bus" \
    "$container" "$@"
}

# Runs curl in the container against the dashboard, with the given arguments and path last.
dashboard() {
  local path=$1
  shift
  docker exec "$container" curl --silent --show-error "$@" "$DASHBOARD$path"
}

# Prints the HTTP status of a request to the dashboard.
status() {
  dashboard "$@" --output /dev/null --write-out '%{http_code}'
}

# Retries a command every 0.2 seconds until it succeeds or the timeout passes.
wait_for() {
  local what=$1
  shift
  local deadline=$((SECONDS + TIMEOUT_SECONDS))
  until "$@" > /dev/null 2>&1; do
    ((SECONDS < deadline)) || die "timed out waiting for $what"
    sleep 0.2
  done
  printf 'e2e: ready: %s\n' "$what"
}

check() {
  local what=$1 expected=$2 actual=$3
  [[ "$actual" == "$expected" ]] || die "$what: expected '$expected', got '$actual'"
  printf 'e2e: ok: %s\n' "$what"
}

manager_running() {
  local state
  state=$(as_tester systemctl --user is-system-running) || true
  [[ "$state" == running || "$state" == degraded ]]
}

unit_is() {
  [[ "$(as_tester systemctl --user is-active "$1")" == "$2" ]]
}

health_is() {
  dashboard /api/units | jq --exit-status --arg id "$1" --arg health "$2" \
    '.units[] | select(.id == $id) | .health == $health'
}

# Sets Enabled= of the web unit to true or false through the API, and prints the answered unit's
# setting.
toggle() {
  dashboard /api/units/web-id/enabled --fail --header "Origin: $DASHBOARD" \
    --header "$JSON" --data "{\"enabled\":$1}" | jq --raw-output .enabled
}

# Prints the path of the script that the dashboard's page loads.
script_path() {
  dashboard / | grep --only-matching --extended-regexp '/assets/[^"]+\.js'
}

# Prints the Content-Type of a response of the dashboard.
content_type() {
  dashboard "$1" --output /dev/null --write-out '%{content_type}'
}

main() {
  local root
  root=$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
  cd -- "$root"
  trap cleanup EXIT

  # The binary embeds the dashboard that the front end's build writes to web/dist.
  npm --prefix web ci --silent
  npm --prefix web run --silent build > /dev/null
  rustup target add "$TARGET"
  cargo build --locked --release --target "$TARGET"
  context=$(mktemp -d)
  cp -R e2e/. "$context"
  cp "target/$TARGET/release/hearth" "$context/hearth"
  docker build --quiet --tag "$IMAGE" "$context" > /dev/null

  # systemd as PID 1 needs a writable cgroup hierarchy and tmpfs mounts on /run and /run/lock.
  container=$(docker run --detach --privileged --cgroupns=host \
    --volume /sys/fs/cgroup:/sys/fs/cgroup:rw --tmpfs /run --tmpfs /run/lock "$IMAGE")
  wait_for "the user manager" manager_running

  check "the first apply enables and starts both units" \
    $'tick: enabled\ntick: started\nweb-id: enabled\nweb-id: started' "$(as_tester hearth apply)"
  check "the second apply changes nothing" "" "$(as_tester hearth apply)"
  check "list prints both units" "tick web-id" \
    "$(as_tester hearth list --json | jq --raw-output '[.units[].id] | join(" ")')"

  as_tester systemctl --user start hearth.service
  wait_for "the dashboard" dashboard /api/units --fail
  wait_for "the web unit to be healthy" health_is web-id healthy
  check "the timer is active" "true" "$(health_is tick active)"
  check "the dashboard serves the app" "1" "$(dashboard / | grep --count '<div id="app"></div>')"
  check "the dashboard serves its script" "text/javascript" "$(content_type "$(script_path)")"
  check "the dashboard serves its icon" "image/svg+xml" "$(content_type /favicon.svg)"
  check "the proxy serves the unit's root" "1" \
    "$(dashboard /web-id/ | grep --count 'href="health"')"
  check "the proxy serves a unit's file" "ok" "$(dashboard /web-id/health)"
  check "another host is misdirected" "421" "$(status / --header 'Host: evil.example')"

  check "a toggle without Origin is forbidden" "403" \
    "$(status /api/units/web-id/enabled --header "$JSON" --data '{"enabled":false}')"
  check "toggling off answers the unit disabled" "false" "$(toggle false)"
  wait_for "the web unit to stop" unit_is web.service inactive
  check "toggling off edits the file" "Enabled=no" \
    "$(as_tester grep '^Enabled=' .config/systemd/user/web.service)"
  check "toggling off disables the unit" "disabled" \
    "$(as_tester systemctl --user is-enabled web.service || true)"

  check "toggling on answers the unit enabled" "true" "$(toggle true)"
  wait_for "the web unit to start" unit_is web.service active
  check "apply after the toggles changes nothing" "" "$(as_tester hearth apply)"
  printf 'e2e: passed\n'
}

main "$@"
