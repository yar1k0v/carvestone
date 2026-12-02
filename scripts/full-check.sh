#!/usr/bin/env bash
# Runs the full checks in one call, each step through scripts/check.sh, and stops at the first failure.
# The steps: format, clippy with warnings as errors, the build. There are no tests yet.
# Usage: scripts/full-check.sh [--dry-run]
# --dry-run prints each command it would run and runs none.
# It exits with the exit code of the failing step, or 2 on bad arguments.
set -u

usage="usage: scripts/full-check.sh [--dry-run]"
dry=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) dry=1 ;;
    *) echo "$usage" >&2; exit 2 ;;
  esac
done

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

# run <name> <command...>: one step, named full-<name> in docs/agent-scratch.
run() {
  name="$1"
  shift
  if [ "$dry" -eq 1 ]; then
    echo "full-$name: $*"
    return 0
  fi
  bash scripts/check.sh "full-$name" "$@"
  code=$?
  if [ "$code" -ne 0 ]; then
    echo "full checks: failed at $name"
    exit "$code"
  fi
}

run fmt cargo fmt --all --check
run clippy cargo clippy --workspace --all-targets -- -D warnings
run build cargo build --bin stone

if [ "$dry" -eq 0 ]; then
  echo "full checks: passed"
fi
