#!/usr/bin/env bash
# Builds the release binary and copies it into a folder that is on PATH.
# Usage: scripts/install.sh [--force] [--replace-old] [DIR]
# DIR defaults to ~/.local/bin.
# A stone 0.7 or newer that is already there is replaced only with --force.
# A stone older than 0.7 is replaced only with --replace-old; --force is not enough. The old stone has
# commands this one does not have, and agent rules and hooks on the machine may still call them.
set -euo pipefail

usage="usage: scripts/install.sh [--force] [--replace-old] [DIR]"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"

force=0
replace_old=0
dir=""
for arg in "$@"; do
  case "$arg" in
    --force) force=1 ;;
    --replace-old) replace_old=1 ;;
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
if [ -e "$dir/$bin" ]; then
  version="$("$dir/$bin" --version 2>/dev/null || true)"
  case "$version" in
    # 0.0 to 0.6, and a file that does not answer --version, count as the old stone.
    "stone 0."[0-6]|"stone 0."[0-6][!0-9]*|"") old=1 ;;
    "stone "[0-9]*) old=0 ;;
    *) old=1 ;;
  esac
  if [ "$old" -eq 1 ]; then
    cat >&2 <<EOF
$dir/$bin is an old stone (${version:-version unknown}), from before 0.7.
stone 0.7 does not have these commands of the old one:
  recall, forget, brief, get, list, code outline, history, arch, new, edit, link, task, config, delete,
  hook, skills, self, instructions, project, mcp, serve, and remember --kind.
  context, find, check, init and remember are still there, with other arguments and other output.
Agent rules, skills and harness hooks on this machine that call them fail once the old stone is replaced.
The two can live side by side: install 0.7 into another folder (scripts/install.sh DIR) and call it by
its path, or put that folder before this one on PATH only where the new stone is wanted.
EOF
    if [ "$replace_old" -eq 0 ]; then
      echo "Nothing was installed. Pass --replace-old to replace the old stone anyway; --force is not enough." >&2
      exit 1
    fi
    echo "--replace-old was given: replacing it." >&2
  elif [ "$force" -eq 0 ] && [ "$replace_old" -eq 0 ]; then
    echo "$dir/$bin exists ($version). Pass --force to replace it." >&2
    exit 1
  fi
fi

cd "$root"
cargo build --release --locked --bin stone
mkdir -p "$dir"
cp "${CARGO_TARGET_DIR:-target}/release/$bin" "$dir/$bin"
echo "installed $("$dir/$bin" --version) in $dir"
case ":$PATH:" in
  *":$dir:"*)
    first="$(command -v stone || true)"
    if [ -n "$first" ] && [ "$first" != "$dir/$bin" ] && [ "$first" != "$dir/stone" ]; then
      echo "another stone comes first on PATH and is the one that runs: $first ($("$first" --version 2>/dev/null || echo "version unknown"))"
    fi
    ;;
  *) echo "$dir is not on PATH; add it, or call $dir/$bin" ;;
esac
