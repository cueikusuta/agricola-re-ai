#!/usr/bin/env python3
"""Extract card IDs from a PR's Card: lines and changed file paths.

Prints the sorted, deduplicated uppercase IDs as one comma-separated line.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import sys

BODY_CARD_RE = re.compile(r"(?<![A-Z0-9_])[A-Z][0-9]{3}(?![A-Z0-9_])")
PATH_CARD_RE = re.compile(r"(?i)(?<![A-Z0-9])([A-E][0-9]{3})(?![A-Z0-9])")


def cards_from_body(body: str) -> set[str]:
    cards: set[str] = set()
    for line in body.splitlines():
        match = re.match(r"(?i)^\s*card:\s*(.*)", line)
        if not match or match[1].startswith("<"):
            continue
        cards.update(BODY_CARD_RE.findall(match[1].upper()))
    return cards


def cards_from_changed_files(changed_files: list[str]) -> set[str]:
    cards: set[str] = set()
    for raw_path in changed_files:
        path = raw_path.strip()
        if not path:
            continue
        cards.update(match.upper() for match in PATH_CARD_RE.findall(path))
    return cards


def extract_cards(body: str, changed_files: list[str]) -> list[str]:
    return sorted(cards_from_body(body) | cards_from_changed_files(changed_files))


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--body-file", type=Path, help="file containing the PR body")
    parser.add_argument("--changed-files-file", type=Path, help="file with one changed path per line")
    args = parser.parse_args(argv)
    try:
        body = args.body_file.read_text(encoding="utf-8") if args.body_file else ""
        changed = (
            args.changed_files_file.read_text(encoding="utf-8").splitlines()
            if args.changed_files_file
            else []
        )
    except OSError as exc:
        print(f"failed to read scope input: {exc}", file=sys.stderr)
        return 2
    print(",".join(extract_cards(body, changed)))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
