#!/usr/bin/env bash
# Runs a command, keeps its full output in docs/agent-scratch/<label>.txt and prints only the result lines.
# Usage: scripts/check.sh <label> <command...>
# On failure it prints the first problem lines. It always prints `exit <code>` and the log path.
# It exits with the exit code of the command, or 2 on bad arguments.
set -u

usage="usage: scripts/check.sh <label> <command...>"
if [ "$#" -lt 2 ]; then
  echo "$usage" >&2
  exit 2
fi

label="$1"
case "$label" in
  # The first character is a letter or digit, so the label is never empty, `.` or `..`.
  ""|[!A-Za-z0-9]*|*[!A-Za-z0-9._-]*) echo "$usage" >&2; exit 2 ;;
esac

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

mkdir -p docs/agent-scratch
log="docs/agent-scratch/$label.txt"
shift

"$@" >"$log" 2>&1
code=$?

if [ "$code" -ne 0 ]; then
  # Each hit comes with the 6 lines after it: they hold the `-->` location of a compile
  # error. Overlapping blocks print each line once. Windows tools may end lines with CR.
  problems="$(awk '
    { sub(/\r$/, "") }
    /error|warning|panicked/ { ctx = 7 }
    ctx > 0 { ctx--; if (shown < 40) { print; shown++ } }
  ' "$log")"
  if [ -n "$problems" ]; then
    echo "$problems"
  else
    tail -n 15 "$log"
  fi
fi

echo "exit $code"
echo "log: $log"
exit "$code"
