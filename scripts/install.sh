#!/usr/bin/env bash
# Builds the release binary and copies it into a folder that is on PATH.
# Usage: scripts/install.sh [--force] [DIR]
# DIR defaults to ~/.local/bin. A stone that is already there is replaced only with --force.
set -euo pipefail

usage="usage: scripts/install.sh [--force] [DIR]"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

force=0
dir=""
for arg in "$@"; do
  case "$arg" in
    --force) force=1 ;;
    -h|--help) echo "$usage"; exit 0 ;;
    -*) echo "$usage" >&2; exit 2 ;;
    *)
      if [ -n "$dir" ]; then
        echo "$usage" >&2
        exit 2
      fi
      dir="$arg"
      ;;
  esac
done
dir="${dir:-$HOME/.local/bin}"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) bin=stone.exe ;;
  *) bin=stone ;;
esac

# Checked before the build, so a refusal costs no build time.
if [ -e "$dir/$bin" ] && [ "$force" -eq 0 ]; then
  echo "$dir/$bin exists ($("$dir/$bin" --version 2>/dev/null || echo "version unknown")). Pass --force to replace it." >&2
  exit 1
fi

cd "$root"
cargo build --release --locked --bin stone
mkdir -p "$dir"
cp "${CARGO_TARGET_DIR:-target}/release/$bin" "$dir/$bin"
echo "installed $("$dir/$bin" --version) in $dir"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "$dir is not on PATH; add it, or call $dir/$bin" ;;
esac
