#!/usr/bin/env python3
"""Check per-card web and simulator test execution records.

``data/bga-card-base-ledger.csv`` and
``data/bga-card-specs/<ID>.json`` carry two execution-status fields beside
``implementation_status``:

* ``web_test_status``: has a card-specific Web test been executed and passed?
* ``simulator_test_status``: has a card-specific simulator test been executed
  and passed?

Both use the closed vocabulary ``not_run`` / ``passed`` / ``failed`` /
``not_applicable``.  A ``passed`` value needs static evidence in this tree:

* Web test evidence: a card-specific browser E2E file under ``tests/e2e/``
  (the card id appears in the file name) or a card-named test function under
  ``src/web/tests.rs`` / ``src/web/tests/``.
* Simulator test evidence: an owning Rust test discovered by
  ``check_bga_card_status_consistency.SourceIndex``.

The check is source-consistency only.  It does not execute the tests.
"""
from __future__ import annotations

from collections import Counter
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]

TEST_STATUSES = ("not_run", "passed", "failed", "not_applicable")
TEST_STATUS_FIELDS = ("web_test_status", "simulator_test_status")
E2E_DIR = ROOT / "tests" / "e2e"
WEB_TEST_FILES = (ROOT / "src" / "web" / "tests.rs", ROOT / "src" / "web" / "tests")
CARD_ID_RE = re.compile(r"[A-E]\d{3}")
E2E_CARD_RE = re.compile(r"([a-e]\d{3})")
WEB_TEST_FN_RE = re.compile(r"\bfn\s+([a-e]\d{3})_")


def web_test_evidence() -> set[str]:
    """Card ids with a card-specific Web test in the repository."""
    cards: set[str] = set()
    if E2E_DIR.is_dir():
        for path in sorted(E2E_DIR.glob("*.test.cjs")):
            for match in E2E_CARD_RE.findall(path.stem.lower()):
                cards.add(match.upper())
    for target in WEB_TEST_FILES:
        files = (
            [target]
            if target.is_file()
            else sorted(target.rglob("*.rs")) if target.is_dir() else []
        )
        for path in files:
            text = path.read_text(encoding="utf-8")
            for match in WEB_TEST_FN_RE.finditer(text):
                cards.add(match.group(1).upper())
    return cards


def simulator_test_evidence() -> set[str]:
    """Card ids with an owning Rust test (the simulator test suite)."""
    scripts = str(ROOT / "scripts")
    if scripts not in sys.path:
        sys.path.insert(0, scripts)
    from check_bga_card_status_consistency import SourceIndex

    return set(SourceIndex().tested)


def check(
    ledger_rows: list[dict[str, str]],
    specs: dict[str, dict],
    *,
    web_evidence: set[str] | None = None,
    simulator_evidence: set[str] | None = None,
) -> dict:
    """Validate values, ledger/spec agreement, and evidence for ``passed``."""
    errors: list[str] = []
    ledger_counts: dict[str, Counter] = {field: Counter() for field in TEST_STATUS_FIELDS}
    spec_counts: dict[str, Counter] = {field: Counter() for field in TEST_STATUS_FIELDS}
    if web_evidence is None:
        web_evidence = web_test_evidence()
    if simulator_evidence is None:
        simulator_evidence = simulator_test_evidence()
    evidence_sets = {
        "web_test_status": web_evidence,
        "simulator_test_status": simulator_evidence,
    }

    for row in ledger_rows:
        card_id = row.get("card_id", "")
        spec = specs.get(card_id)
        review = (spec or {}).get("review") or {}
        for field in TEST_STATUS_FIELDS:
            ledger_value = row.get(field, "")
            spec_value = review.get(field, "")
            ledger_counts[field][ledger_value] += 1
            spec_counts[field][spec_value] += 1
            if ledger_value not in TEST_STATUSES:
                errors.append(f"{card_id}: invalid ledger {field} {ledger_value!r}")
            elif ledger_value == "passed" and card_id not in evidence_sets[field]:
                errors.append(
                    f"{card_id}: ledger {field} is passed without {field} evidence"
                )
            if spec is None:
                continue
            if spec_value not in TEST_STATUSES:
                errors.append(f"{card_id}: invalid spec {field} {spec_value!r}")
            elif spec_value != ledger_value:
                errors.append(
                    f"{card_id}: ledger {field} is {ledger_value!r} but spec says {spec_value!r}"
                )

    return {
        "ledger_by_field": {
            field: dict(sorted(ledger_counts[field].items()))
            for field in TEST_STATUS_FIELDS
        },
        "spec_by_field": {
            field: dict(sorted(spec_counts[field].items()))
            for field in TEST_STATUS_FIELDS
        },
        "web_evidence_cards": len(web_evidence),
        "simulator_evidence_cards": len(simulator_evidence),
        "errors": errors,
    }
