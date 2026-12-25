#!/usr/bin/env bash
#desc           :Runs every gate: the dashboard's type check, lint, format, unit tests with a line
#                coverage floor, and build freshness; then the lock check, format, lint, and the
#                tests with a line coverage floor.
#===============================================================================

set -euo pipefail

readonly COVERAGE_FLOOR=90

die() {
  printf '%s\n' "$@" >&2
  exit 1
}

# The binary embeds web/dist, so the committed build must be the build of the sources. The unit
# tests' coverage floor is set in web/vite.config.ts.
check_web() {
  npm --prefix web ci --silent
  npm --prefix web run --silent typecheck
  npm --prefix web run --silent lint
  npm --prefix web run --silent format:check
  npm --prefix web test --silent
  npm --prefix web run --silent build > /dev/null
  [[ -z "$(git status --porcelain -- web/dist)" ]] ||
    die 'web/dist differs from a build of web/src; commit the output of npm --prefix web run build'
}

main() {
  local root
  root=$(CDPATH="" cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
  cd -- "$root"
  check_web
  cargo metadata --locked --format-version 1 > /dev/null
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  cargo llvm-cov --locked --fail-under-lines "$COVERAGE_FLOOR"
}

main "$@"
