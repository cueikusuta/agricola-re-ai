#!/usr/bin/env python3
"""Transcribe verbatim card text into the BGA reference base ledger.

Issue #542.  The base ledger (``data/bga-card-base-ledger.csv``) records each
card's *source page* in ``source_url``.  This script reads that page and copies
the card body text (効果 row on a card detail page, 説明文 cell on the BGA
unimplemented list) into a new ``card_text`` column, as-is.

Rules encoded here:

* the text is transcribed from the source page body only.  Spec-JSON summaries,
  meta descriptions and search snippets are never used: WordPress meta
  descriptions are truncated mid-sentence and produced the broken half-lines
  that PR #474 shipped (e.g. ``…左隣のプレイヤーの手札`` without ``に入れる。``);
* old ``?p=`` detail URLs redirect (301) to the current ``/cardlist_N/`` pages,
  so redirects are followed and the final URL is recorded per card;
* cards whose recorded source page carries no body text keep an empty
  ``card_text`` and get the reason appended to ``notes``;
* every fetch is cached under ``.work/`` (git-ignored) and honours robots.txt,
  reusing the collector conventions of ``scripts/collect_bga_card_data.py``.

Usage::

    python3 scripts/collect_card_text.py --out data/bga-card-base-ledger.csv
"""

from __future__ import annotations

import argparse
import csv
import hashlib
import html as html_module
import json
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "data" / "bga-card-base-ledger.csv"
ROBOTS = "https://agricola.cloudfree.jp/robots.txt"
USER_AGENT = "agricola-re-ai-card-data/1.0 (reproducible reference collector)"
TEXT_COLUMN = "card_text"
NOTES_COLUMN = "notes"


def strip_tags(fragment: str) -> str:
    """Return the visible text of one HTML fragment (tags dropped).

    ``<br>`` line breaks and HTML source indentation collapse to single
    spaces so every ledger field stays on one CSV line; ideographic spaces
    are real characters and are kept as-is.
    """
    text = re.sub(r"<br\s*/?>", " ", fragment)
    text = re.sub(r"<[^>]+>", "", text)
    text = html_module.unescape(text)
    return re.sub(r"[ \t\r\n]+", " ", text)


def table_rows(source: str) -> list[str]:
    return re.findall(r"<tr[^>]*>(.*?)</tr>", source, re.S)


def row_cells(row: str) -> list[str]:
    return [strip_tags(cell).strip() for cell in re.findall(r"<t[dh][^>]*>(.*?)</t[dh]>", row, re.S)]


def parse_detail_effect(source: str) -> str | None:
    """Card detail page: the 効果 label row is followed by its value row."""
    rows = table_rows(source)
    for index, row in enumerate(rows):
        cells = row_cells(row)
        if not cells or cells[0] != "効果" or index + 1 >= len(rows):
            continue
        value_cells = re.findall(r"<t[dh][^>]*>(.*?)</t[dh]>", rows[index + 1], re.S)
        if not value_cells:
            continue
        text = strip_tags(value_cells[0]).strip()
        if text:
            return text
    return None


def parse_unimplemented_description(source: str, card_id: str) -> str | None:
    """BGA unimplemented list: one table row per card with a 説明文 cell."""
    for row in table_rows(source):
        cells = row_cells(row)
        if card_id in cells:
            match = re.search(r"class='[^']*_description\s*'[^>]*>(.*?)</td>", row, re.S)
            if match:
                text = strip_tags(match.group(1)).strip()
                if text:
                    return text
    return None


def cache_file(cache: Path, url: str) -> Path:
    return cache / (hashlib.sha256(url.encode("utf-8")).hexdigest()[:20] + ".html")


def load_robots(cache: Path, refresh: bool) -> list[str]:
    try:
        text = fetch(ROBOTS, cache, refresh, 0.2)
    except SystemExit:
        return []
    patterns: list[str] = []
    active = False
    for line in text.splitlines():
        line = line.strip()
        lowered = line.lower()
        if lowered.startswith("user-agent:"):
            active = line.split(":", 1)[1].strip() == "*"
        elif active and lowered.startswith("disallow:"):
            patterns.append(line.split(":", 1)[1].strip())
    return patterns


def disallowed(url: str, robots: list[str]) -> bool:
    path = re.sub(r"^https?://[^/]+", "", url)
    for pattern in robots:
        if pattern.endswith("$"):
            if path.endswith(pattern[:-1]):
                return True
        elif pattern and path.startswith(pattern):
            return True
    return False


def fetch(url: str, cache: Path, refresh: bool, delay: float) -> str:
    path = cache_file(cache, url)
    if path.exists() and not refresh:
        return path.read_text(encoding="utf-8", errors="replace")
    request = urllib.request.Request(url, headers={"User-Agent": USER_AGENT})
    try:
        with urllib.request.urlopen(request, timeout=60) as response:
            body = response.read()
    except urllib.error.URLError as exc:  # pragma: no cover - network dependent
        raise SystemExit(f"failed to fetch {url}: {exc}") from exc
    cache.mkdir(parents=True, exist_ok=True)
    path.write_bytes(body)
    time.sleep(delay)
    return body.decode("utf-8", errors="replace")


def append_note(notes: str, reason: str) -> str:
    return f"{notes};{reason}" if notes else reason


def build(args: argparse.Namespace) -> tuple[list[dict[str, str]], dict[str, object]]:
    with BASE.open(encoding="utf-8-sig", newline="") as handle:
        reader = csv.DictReader(handle)
        rows = list(reader)
        columns = list(reader.fieldnames or [])
    if len(rows) != 840:
        raise SystemExit(f"base ledger must hold 840 rows, found {len(rows)}")
    if TEXT_COLUMN in columns:
        raise SystemExit(f"{TEXT_COLUMN} column already exists; nothing to transcribe")
    if NOTES_COLUMN not in columns:
        raise SystemExit("base ledger has no notes column for unavailable-text reasons")

    robots = load_robots(args.cache, args.refresh)
    unimplemented_source: dict[str, str] = {}
    transcribed = 0
    unavailable = 0
    empty_text = 0
    for row in rows:
        card_id = row["card_id"]
        source_url = row["source_url"]
        if TEXT_COLUMN in row and row[TEXT_COLUMN]:
            continue
        text: str | None = None
        reason = ""
        if source_url.endswith("/unimplemented/"):
            if not unimplemented_source:
                if disallowed(source_url, robots):
                    raise SystemExit(f"robots.txt disallows {source_url}")
                unimplemented_source["page"] = fetch(source_url, args.cache, args.refresh, args.delay)
            text = parse_unimplemented_description(unimplemented_source["page"], card_id)
            if text is None:
                reason = "card_text_unavailable: 出典ページ(BGA未実装一覧)に本文なし"
        elif source_url:
            if disallowed(source_url, robots):
                raise SystemExit(f"robots.txt disallows {source_url}")
            source = fetch(source_url, args.cache, args.refresh, args.delay)
            text = parse_detail_effect(source)
            if text is None:
                reason = "card_text_unavailable: 出典ページに効果文の本文なし"
        else:
            reason = "card_text_unavailable: source_url 未設定"
        if text is None:
            row[TEXT_COLUMN] = ""
            row[NOTES_COLUMN] = append_note(row.get(NOTES_COLUMN, ""), reason)
            unavailable += 1
            print(f"{card_id}: {reason}", file=sys.stderr)
        else:
            row[TEXT_COLUMN] = text
            transcribed += 1
        if text is not None and not text.strip():
            empty_text += 1

    summary = {
        "rows": len(rows),
        "card_text_transcribed": transcribed,
        "card_text_unavailable": unavailable,
        "card_text_empty_strings": empty_text,
        "column_appended": TEXT_COLUMN,
    }
    return rows, {"rows": rows, "columns": columns + [TEXT_COLUMN], "summary": summary}


def write_ledger(rows: list[dict[str, str]], columns: list[str], out: Path) -> None:
    out.parent.mkdir(parents=True, exist_ok=True)
    # LF line endings and a UTF-8 BOM match the ledger's on-disk format; the
    # csv module would otherwise emit CRLF on Windows.
    with out.open("w", encoding="utf-8-sig", newline="") as handle:
        writer = csv.DictWriter(handle, fieldnames=columns, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=ROOT / ".work" / "card-text-cache")
    parser.add_argument("--out", type=Path, default=BASE)
    parser.add_argument("--delay", type=float, default=0.2)
    parser.add_argument("--refresh", action="store_true")
    args = parser.parse_args()
    rows, meta = build(args)
    write_ledger(rows, meta["columns"], args.out)
    print(json.dumps(meta["summary"], ensure_ascii=False, indent=2))
    return 0


if __name__ == "__main__":
    sys.exit(main())