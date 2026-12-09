"""Temporary CI helper: copy Rust diagnostics into GitHub check annotations."""

from __future__ import annotations

import subprocess
import sys


def relevant_output(lines: list[str], label: str) -> list[str]:
    if label == "rustfmt":
        return lines[:500]

    keep: set[int] = set()
    for index, line in enumerate(lines):
        interesting = (
            line.startswith("error")
            or line.startswith("warning:")
            or "could not compile" in line
            or "test result:" in line
            or "panicked at" in line
            or " FAILED" in line
            or line.strip().startswith("FAIL")
            or "failures:" in line
        )
        if interesting:
            keep.update(range(max(0, index - 1), min(len(lines), index + 7)))

    if not keep:
        keep.update(range(max(0, len(lines) - 60), len(lines)))
    return [lines[index] for index in sorted(keep)]


def main() -> int:
    if len(sys.argv) < 3:
        raise SystemExit("usage: e144_ci_diagnostics.py LABEL -- COMMAND [ARGS...]")
    label = sys.argv[1]
    command = sys.argv[2:]
    if command and command[0] == "--":
        command = command[1:]
    if not command:
        raise SystemExit("missing command")

    result = subprocess.run(command, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)
    sys.stdout.write(result.stdout)
    lines = result.stdout.splitlines()
    selected = "\n".join(relevant_output(lines, label))
    if not selected:
        selected = "No diagnostic output was captured."
    selected = selected[:30000]
    for part_number, start in enumerate(range(0, len(selected), 3000), 1):
        part = selected[start : start + 3000]
        escaped = part.replace("%", "%25").replace("\r", "%0D").replace("\n", "%0A")
        print(f"::error title=Rust CI {label} diagnostics part {part_number}::{escaped}")
    print(f"{label} diagnostic command exited with status {result.returncode}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
