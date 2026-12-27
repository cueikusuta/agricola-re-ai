#!/usr/bin/env python3
"""Check that Web decision view types emitted by the server have a client handler.

The Web layer emits pending decisions with a "type" string. web/index.html must
branch on every emitted type; otherwise the stock Web UI stops with
"現在のWeb操作ではこの選択を扱えません". This is a static, deterministic check.
Pending decisions that never produce a Web view ("unsupported") and dynamic
pending types are covered separately by the reviewer checklist.
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

VIEW_SOURCES = (
    "src/web.rs",
    "src/paper_knife.rs",
    "src/returning_home.rs",
)
VIEW_SOURCE_GLOBS = ("src/web/*.rs",)
SKIP_SOURCES = {"src/web/tests.rs"}
UNSUPPORTED_TYPE = "unsupported"
UNHANDLED_ALLOWLIST = {
    "apiary_sow": "existing unhandled view",
    "e097_beneficiary_play": "E097: recorded in spec unresolved_fields",
    "plow_fields": "existing unhandled view (PaidPlow uses paid_plow/additional_plow)",
    "return_stable_for_minor": "D102: existing unhandled view",
    "spend_resource": "existing unhandled view (shared with C057 etc.)",
}
EMITTED_TYPE_RE = re.compile(r'"type"\s*:\s*"([a-z0-9_]+)"')
DYNAMIC_PLOW_TYPE_RE = re.compile(r'\(\s*"([a-z0-9_]+)"\s*,\s*"[A-Z]\d{3}"')
CLIENT_TYPE_RE = re.compile(r'decision\??\.type\s*[!=]==?\s*"([a-z0-9_]+)"')


def view_sources(root: Path) -> list[Path]:
    paths = [root / name for name in VIEW_SOURCES]
    for pattern in VIEW_SOURCE_GLOBS:
        paths.extend(sorted(root.glob(pattern)))
    return [path for path in paths if path.is_file() and str(path.relative_to(root)).replace("\\", "/") not in SKIP_SOURCES]


def emitted_decision_types(root: Path) -> dict[str, str]:
    types: dict[str, str] = {}
    for path in view_sources(root):
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        for match in EMITTED_TYPE_RE.finditer(text):
            name = match.group(1)
            if name == UNSUPPORTED_TYPE:
                continue
            line = text.count("\n", 0, match.start()) + 1
            types.setdefault(name, f"{rel}:{line}")
        if rel == "src/web/paid_plow.rs":
            for match in DYNAMIC_PLOW_TYPE_RE.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                types.setdefault(match.group(1), f"{rel}:{line}")
    return types


def handled_decision_types(root: Path) -> set[str]:
    html = (root / "web/index.html").read_text(encoding="utf-8")
    return set(CLIENT_TYPE_RE.findall(html))


def check(root: Path) -> list[tuple[str, str]]:
    handled = handled_decision_types(root)
    return [
        (name, location)
        for name, location in sorted(emitted_decision_types(root).items())
        if name not in handled and name not in UNHANDLED_ALLOWLIST
    ]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args(argv)
    missing = check(args.root)
    if missing:
        print("Web decision types emitted by the server without a web/index.html handler:", file=sys.stderr)
        for name, location in missing:
            print(f"  - {name} ({location})", file=sys.stderr)
        print(
            "Add a render/submit branch for each type in web/index.html, or add it to UNHANDLED_ALLOWLIST in this script with the unresolved spec record.",
            file=sys.stderr,
        )
        return 1
    print("Web decision type wiring: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
