#!/usr/bin/env bash
set -euo pipefail

if [[ $# -ne 1 || -z "$1" ]]; then
  echo "Usage: $0 <test_target_or_lib_filter>" >&2
  exit 2
fi

TARGET="$1"

# Resolve Python 3 interpreter (prefer python3, fall back to python if needed).
if command -v python3 >/dev/null 2>&1 && python3 -c "import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)" >/dev/null 2>&1; then
  PYTHON="python3"
elif command -v python >/dev/null 2>&1 && python -c "import sys; raise SystemExit(0 if sys.version_info >= (3, 10) else 1)" >/dev/null 2>&1; then
  PYTHON="python"
else
  echo "Error: Python 3.10+ interpreter (python3) not found in PATH." >&2
  exit 1
fi

exec "$PYTHON" "$(dirname "$0")/pre_pr_gate.py" "$TARGET"
