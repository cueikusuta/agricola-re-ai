#!/usr/bin/env python3
"""Check relative Markdown links and repository path references under docs/.

Usage:
    python3 scripts/check_docs_links.py
    python3 scripts/check_docs_links.py --json
    python3 scripts/check_docs_links.py --self-test

The checker covers two kinds of references in docs/**/*.md:
1. relative Markdown links/images and reference definitions
2. repository-relative paths written in inline code spans, such as
   `scripts/example.py`, `tests/example.rs`, or `.github/workflows/ci.yml`

External URLs, anchors-only links, fenced code blocks, and obvious path
placeholders (`<ID>`, `*`, `###`, `Xxx`, ...) are ignored. Intentional
references to files that existed at the time of a historical report are
recorded with a reason in scripts/docs_link_allowlist.json.
"""
from __future__ import annotations

import argparse
import json
import re
import sys
import tempfile
import urllib.parse
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
ALLOWLIST_PATH = Path(__file__).resolve().parent / "docs_link_allowlist.json"
REPO_ROOTS = (
    ".github/",
    "data/",
    "docs/",
    "schemas/",
    "scripts/",
    "src/",
    "tests/",
    "tests_harness/",
    "web/",
)
LINK_RE = re.compile(r"!?\[[^\]\n]*\]\(([^)\s]+)(?:\s+[\"'][^)]*)?\)")
REF_DEF_RE = re.compile(r"^\s*\[[^\]]+\]:\s*(\S+)")
INLINE_CODE_RE = re.compile(r"`([^`\n]+)`")
FENCE_RE = re.compile(r"^\s*(```|~~~)")
PLACEHOLDER_CHARS = set("<>*?{}[]|$")
CODE_FILE_RE = re.compile(
    r"\.(?:py|sh|ps1|yml|yaml|cjs|js|rs|json|csv|toml|md)$"
)


def load_config(path: Path):
    if not path.exists():
        return {}, {}
    data = json.loads(path.read_text(encoding="utf-8"))
    allowed = data.get("allowed_paths", {})
    historical = data.get("historical_files", {})
    if not isinstance(allowed, dict) or not isinstance(historical, dict):
        raise ValueError("allowed_paths and historical_files must be objects of path -> reason")
    allowed = {str(k).replace("\\", "/"): str(v) for k, v in allowed.items()}
    historical = {str(k).replace("\\", "/"): str(v) for k, v in historical.items()}
    return allowed, historical


def mask_inline_code(line: str) -> str:
    return INLINE_CODE_RE.sub(lambda m: " " * len(m.group(0)), line)


def is_placeholder(value: str) -> bool:
    if any(ch in PLACEHOLDER_CHARS for ch in value):
        return True
    if not value.isascii():
        return True
    if "..." in value or ".." in value:
        return True
    if "###" in value or "Xxx" in value or "xxx" in value:
        return True
    return False


def looks_like_repo_path(value: str) -> bool:
    if not value.startswith(REPO_ROOTS):
        return False
    if not CODE_FILE_RE.search(value):
        return False
    if "::" in value or value.endswith((".", ",")):
        return False
    return True


def check(root: Path, allowlist: dict[str, str], historical_files: dict[str, str] | None = None):
    issues = []
    historical_files = historical_files or {}
    docs = root / "docs"
    if not docs.is_dir():
        return issues
    for md in sorted(docs.rglob("*.md")):
        rel_md = md.relative_to(root).as_posix()
        if rel_md in historical_files:
            continue
        in_fence = False
        for lineno, line in enumerate(md.read_text(encoding="utf-8", errors="ignore").splitlines(), 1):
            if FENCE_RE.match(line):
                in_fence = not in_fence
                continue
            if in_fence:
                continue
            masked = mask_inline_code(line)
            link_targets = []
            for rx in (LINK_RE, REF_DEF_RE):
                link_targets.extend(m.group(1).strip("<>") for m in rx.finditer(masked))
            for target in link_targets:
                if not target or target.startswith("#"):
                    continue
                if re.match(r"^[a-zA-Z][a-zA-Z0-9+.-]*:", target):
                    continue
                path_part = urllib.parse.unquote(target.split("#", 1)[0].split("?", 1)[0])
                if not path_part:
                    continue
                if path_part.startswith("/"):
                    candidate = root / path_part.lstrip("/")
                else:
                    candidate = (md.parent / path_part).resolve()
                try:
                    rel = candidate.relative_to(root.resolve()).as_posix()
                except ValueError:
                    rel = str(candidate)
                key = rel.replace("\\", "/")
                if candidate.exists() or key in allowlist:
                    continue
                issues.append({
                    "file": rel_md, "line": lineno, "kind": "relative-link",
                    "target": target, "resolved": key,
                })
            for m in INLINE_CODE_RE.finditer(line):
                raw = m.group(1).strip()
                parts = [part.strip() for part in raw.split(",")] if len(raw.split(",")) > 1 else [raw]
                for part in parts:
                    if not looks_like_repo_path(part) or is_placeholder(part):
                        continue
                    key = part.rstrip("/")
                    if (root / key).exists() or part in allowlist or key in allowlist:
                        continue
                    issues.append({
                        "file": rel_md, "line": lineno, "kind": "repo-path",
                        "target": part, "resolved": key,
                    })
    return issues


def self_test() -> int:
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        (root / "docs").mkdir()
        (root / "scripts").mkdir()
        (root / "scripts" / "ok.py").write_text("", encoding="utf-8")
        (root / "docs" / "ok.md").write_text(
            "[ok](../scripts/ok.py) `scripts/ok.py` [web](https://example.com) [anchor](#x)\n",
            encoding="utf-8",
        )
        (root / "docs" / "bad.md").write_text(
            "[missing](../scripts/missing.py)\n"
            "`scripts/missing.py`\n"
            "`tests/<ID>.rs`\n"
            "```\n`scripts/ignored.py`\n```\n"
            "`scripts/historical.py`\n",
            encoding="utf-8",
        )
        issues = check(root, {"scripts/historical.py": "historical"})
        kinds = sorted(issue["kind"] for issue in issues)
        targets = sorted(issue["target"] for issue in issues)
        if kinds != ["relative-link", "repo-path"]:
            print("self-test failed: unexpected issue kinds", kinds)
            return 1
        if targets != ["../scripts/missing.py", "scripts/missing.py"]:
            print("self-test failed: unexpected targets", targets)
            return 1
    print("self-test passed")
    return 0


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=ROOT)
    parser.add_argument("--json", action="store_true")
    parser.add_argument("--summary", type=Path, default=None,
                        help="append a Markdown summary to this file (for GITHUB_STEP_SUMMARY)")
    parser.add_argument("--annotate", action="store_true",
                        help="emit a GitHub Actions warning annotation when issues are found")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args(argv)
    if args.self_test:
        return self_test()
    root = args.root.resolve()
    allowed, historical = load_config(ALLOWLIST_PATH)
    issues = check(root, allowed, historical)
    if args.json:
        print(json.dumps({"issue_count": len(issues), "issues": issues}, ensure_ascii=False, indent=2))
    else:
        for issue in issues:
            print(f"{issue['file']}:{issue['line']}: {issue['kind']}: {issue['target']} -> {issue['resolved']}")
        print(f"issues: {len(issues)}")
    if args.annotate and issues:
        print(f"::warning title=Docs link check::docs link/path issues: {len(issues)} (report-only, non-blocking)")
    if args.summary is not None:
        lines = ["### Docs relative links and path references (report-only, non-blocking)", ""]
        if issues:
            lines.append(f"Found {len(issues)} issue(s):")
            lines.append("")
            lines.append("```")
            for issue in issues[:50]:
                lines.append(f"{issue['file']}:{issue['line']}: {issue['kind']}: {issue['target']} -> {issue['resolved']}")
            if len(issues) > 50:
                lines.append(f"... and {len(issues) - 50} more")
            lines.append("```")
        else:
            lines.append("Clean: 0 issues.")
        lines.append("")
        with args.summary.open("a", encoding="utf-8") as fh:
            fh.write("\n".join(lines) + "\n")
    return 1 if issues else 0


if __name__ == "__main__":
    sys.exit(main())
