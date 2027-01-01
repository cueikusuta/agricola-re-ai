#!/usr/bin/env python3
"""Keep the two card status records and the Rust code in step.

Issue #202 handed the 840-card base ledger (``data/bga-card-base-ledger.csv``) and
the per-card specifications (``data/bga-card-specs/<ID>.json``, authored through
``scripts/build_bga_card_specs.py``) over to the Rust card engine.  Both records
carry an ``implementation_status``, batch work updated one side only, and on
2026-12-11 the two disagreed on 67 cards.  The audit reports in ``docs/audit/``
therefore stopped reading the ledger and hand-counted ids in ``src/cards/*.rs``.

This module answers one question per card: *is the recorded status supported by
the Rust source, and do the ledger and the spec agree?*  It never touches
official verification (``docs/card-catalog-ae-audit.csv``, #115), the verified
pools, ``review.status`` or ``review.unresolved_fields``.  Source-only status is
not a correctness claim; see ``docs/rust-effect-migration.md``.

Evidence rules (fail closed):

``not_started``
    the id never appears in production Rust (``#[cfg(test)]`` items and comments
    are stripped before scanning).
``implemented``
    the id is in production code and no owning test exists.
``tested``
    the id is in production code and an owning regression test exists: a
    ``#[test]`` function or test file whose name starts with the lower-case id,
    e.g. ``fn c006_stones_harvested_at_next_field_phase`` or
    ``tests/a006_storage_barn.rs``.
``in_progress``
    "wired, but a printed part is still held open".  That cannot be read from the
    source mechanically, so it is treated as a *held record*: accepted whenever
    the card has a production definition (never for a ``not_started`` card) and
    preferred over a promotion, so a card with an open note is not raised to
    ``tested``.

Usage::

    python3 scripts/check_bga_card_status_consistency.py            # gate
    python3 scripts/check_bga_card_status_consistency.py --json     # report
    python3 scripts/check_bga_card_status_consistency.py --plan     # edits
    python3 scripts/check_bga_card_status_consistency.py --self-test

``scripts/validate_bga_card_specs.py`` calls :func:`check` on every CI run, so the
gate needs no workflow change.  ``--self-test`` runs the rule fixtures; it is the
unit-test suite for a change that may not touch ``tests/``.
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import csv
import hashlib
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
BASE_LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS = ROOT / "data" / "bga-card-specs"
SRC = ROOT / "src"
INTEGRATION_TESTS = ROOT / "tests"

CARD_ID_LITERAL = re.compile(r'"([A-E]\d{3})"')
# An owning test is named after the lower-case id; a bare id inside a test body
# (e.g. a comment-adjacent string) does not count.
OWNING_TEST = re.compile(r"([a-e]\d{3})_[A-Za-z0-9_]*")
OWNING_FILE = re.compile(r"(?:[a-z]+_)*([a-e]\d{3})")
TEST_ITEM = re.compile(
    r"#\[(?:test|ignore|should_panic)[^\]]*\][\s\r\n]*fn\s+([A-Za-z0-9_]+)"
)
STATUSES = ("not_started", "in_progress", "implemented", "tested")
RANK = {status: index for index, status in enumerate(STATUSES)}
LEDGER_COLUMN = "implementation_status"


# --- Rust source scanning ---------------------------------------------------


def _analyze_module():
    """Reuse the repository's one definition of "production Rust code"."""
    scripts = str(ROOT / "scripts")
    if scripts not in sys.path:
        sys.path.insert(0, scripts)
    import analyze_card_unlocks

    return analyze_card_unlocks


def production_code(code: str) -> str:
    return _analyze_module().strip_cfg_test_and_comments(code)


def test_names(code: str) -> list[str]:
    """``#[test]`` function names in ``code``."""
    return TEST_ITEM.findall(code)


def _content_digest(file_texts: dict[str, str]) -> str:
    digest = hashlib.sha256()
    for name in sorted(file_texts):
        digest.update(name.encode("utf-8"))
        digest.update(b"\0")
        digest.update(file_texts[name].encode("utf-8"))
        digest.update(b"\0")
    return digest.hexdigest()


_DEFINITION_ID_CACHE: dict[str, frozenset[str]] = {}
_SCAN_CACHE: dict[tuple[str, str], tuple[dict[str, tuple[str, ...]], dict[str, tuple[str, ...]]]] = {}


def _repository_definition_ids(src_digest: str) -> frozenset[str]:
    """Card ids that ``card_impl_diff`` parses as actual ``CardDefinition`` values.

    A literal id in an ops or helper file is not a card definition; only the
    parsed definitions count as definition evidence. The result depends only on
    the ``src`` texts, so it is memoized by their content digest; a changed
    source tree misses the cache and is re-parsed.
    """
    cached = _DEFINITION_ID_CACHE.get(src_digest)
    if cached is not None:
        return cached
    root = str(ROOT)
    if root not in sys.path:
        sys.path.insert(0, root)
    from scripts.card_impl_diff import collect_sources, index_cards

    definitions, _registry = index_cards(collect_sources())
    ids = frozenset(definition["card_id"] for definition in definitions)
    _DEFINITION_ID_CACHE.clear()
    _DEFINITION_ID_CACHE[src_digest] = ids
    return ids


class SourceIndex:
    """Card ids found in production Rust and the tests that own them."""

    def __init__(self, src: Path = SRC, integration: Path = INTEGRATION_TESTS) -> None:
        self.defined: defaultdict[str, list[str]] = defaultdict(list)
        self.tested: defaultdict[str, list[str]] = defaultdict(list)
        self._scan_src(src)
        self._scan_integration(integration)

    def _scan_src(self, src: Path) -> None:
        if not src.is_dir():
            return
        file_texts: dict[str, str] = {}
        rel_keys: dict[str, str] = {}
        for path in sorted(src.rglob("*.rs")):
            try:
                relative = path.relative_to(ROOT).as_posix()
            except ValueError:
                relative = path.relative_to(src.parent).as_posix()
            scan_key = path.relative_to(src).as_posix()
            text = path.read_text(encoding="utf-8")
            file_texts[scan_key] = text
            rel_keys[scan_key] = relative
        digest = _content_digest(file_texts)
        cache_key = (src.resolve().as_posix(), digest)
        cached = _SCAN_CACHE.get(cache_key)
        if cached is None:
            test_only = _analyze_module().find_out_of_line_cfg_test_paths(file_texts)
            allowed: frozenset[str] | None = None
            if src.resolve() == SRC.resolve():
                allowed = _repository_definition_ids(digest)
            defined: defaultdict[str, list[str]] = defaultdict(list)
            tested: defaultdict[str, list[str]] = defaultdict(list)
            for scan_key, text in file_texts.items():
                relative = rel_keys[scan_key]
                if scan_key not in test_only:
                    for card_id in sorted(set(CARD_ID_LITERAL.findall(production_code(text)))):
                        if allowed is None or card_id in allowed:
                            defined[card_id].append(relative)
                for name in test_names(text):
                    match = OWNING_TEST.match(name)
                    if match:
                        tested[match.group(1).upper()].append(f"{relative}::{name}")
            cached = (
                {card_id: tuple(sites) for card_id, sites in defined.items()},
                {card_id: tuple(names) for card_id, names in tested.items()},
            )
            if len(_SCAN_CACHE) >= 8:
                _SCAN_CACHE.clear()
            _SCAN_CACHE[cache_key] = cached
        for card_id, sites in cached[0].items():
            self.defined[card_id].extend(sites)
        for card_id, names in cached[1].items():
            self.tested[card_id].extend(names)

    def _scan_integration(self, integration: Path) -> None:
        # tests/card_scenarios/ のシナリオテストも所有テストとして数える。
        if not integration.is_dir():
            return
        file_texts: dict[str, str] = {}
        rel_keys: dict[str, str] = {}
        for path in sorted(integration.rglob("*.rs")):
            try:
                relative = path.relative_to(ROOT).as_posix()
            except ValueError:
                relative = path.relative_to(integration.parent).as_posix()
            file_texts[path.relative_to(integration).as_posix()] = path.read_text(
                encoding="utf-8"
            )
            rel_keys[path.relative_to(integration).as_posix()] = relative
        digest = _content_digest(file_texts)
        cache_key = (integration.resolve().as_posix(), digest)
        cached = _SCAN_CACHE.get(cache_key)
        if cached is None:
            tested: defaultdict[str, list[str]] = defaultdict(list)
            for scan_key, text in file_texts.items():
                relative = rel_keys[scan_key]
                for name in test_names(text):
                    match = OWNING_TEST.match(name)
                    if match:
                        tested[match.group(1).upper()].append(f"{relative}::{name}")
                match = OWNING_FILE.match(Path(scan_key).stem)
                if match:
                    tested[match.group(1).upper()].append(f"{relative}::<file>")
            cached = ({}, {card_id: tuple(names) for card_id, names in tested.items()})
            if len(_SCAN_CACHE) >= 8:
                _SCAN_CACHE.clear()
            _SCAN_CACHE[cache_key] = cached
        for card_id, names in cached[1].items():
            self.tested[card_id].extend(names)


# --- records ----------------------------------------------------------------


def load_ledger(path: Path = BASE_LEDGER) -> list[dict]:
    with path.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle))


def load_specs(directory: Path = SPECS) -> dict[str, dict]:
    return {
        spec["card_id"]: spec
        for spec in (
            json.loads(path.read_text(encoding="utf-8"))
            for path in sorted(directory.glob("*.json"))
        )
    }


def evidence(spec: dict, index: SourceIndex) -> dict:
    """What the committed spec name plus the Rust source certify for one card."""
    card_id = spec["card_id"]
    definition = card_id in index.defined
    tests = index.tested.get(card_id, [])
    if not definition:
        certified = "not_started"
    elif tests:
        certified = "tested"
    else:
        certified = "implemented"
    return {
        "defined": definition,
        "definition_sites": index.defined.get(card_id, []),
        "owning_tests": tests,
        "certified": certified,
    }


def allowed_statuses(row: dict) -> tuple[str, ...]:
    """Statuses a record may hold, given its certifiable evidence."""
    if not row["defined"]:
        return ("not_started",)
    return tuple(status for status in STATUSES if RANK[status] <= RANK[row["certified"]])


def target_status(row: dict, ledger: str, spec: str) -> str:
    """Status both records should hold, without inventing unverified work."""
    allowed = allowed_statuses(row)
    if "in_progress" in (ledger, spec) and "in_progress" in allowed:
        # A held record wins: propagate it instead of promoting the pair.
        return "in_progress"
    highest = max((ledger, spec), key=lambda value: RANK[value])
    if highest in allowed:
        return highest
    # The claim is stronger than the evidence: lower it to what is certified.
    return max(allowed, key=RANK.get)


def check(
    ledger_rows: list[dict] | None = None,
    specs: dict[str, dict] | None = None,
    index: SourceIndex | None = None,
    expected_rows: int | None = 840,
) -> dict:
    """Check one ledger/spec pair; ``expected_rows=None`` relaxes the row floor."""
    ledger_rows = load_ledger() if ledger_rows is None else ledger_rows
    specs = load_specs() if specs is None else specs
    index = SourceIndex() if index is None else index

    errors: list[str] = []
    ids = [row.get("card_id", "") for row in ledger_rows]
    if expected_rows is not None and len(ids) != expected_rows:
        errors.append(f"base ledger must hold {expected_rows} rows, found {len(ids)}")
    if len(set(ids)) != len(ids):
        errors.append("base ledger contains duplicate card ids")
    if set(ids) != set(specs):
        errors.append(
            "base ledger and specs disagree on ids "
            f"(missing={sorted(set(ids) - set(specs))}, extra={sorted(set(specs) - set(ids))})"
        )

    ledger_by_status: Counter[str] = Counter()
    spec_by_status: Counter[str] = Counter()
    plan: list[dict] = []
    for row in ledger_rows:
        card_id = row.get("card_id", "")
        spec = specs.get(card_id)
        if spec is None:
            continue
        ledger_value = row.get(LEDGER_COLUMN, "")
        spec_value = (spec.get("review") or {}).get("implementation_status", "")
        ledger_by_status[ledger_value] += 1
        spec_by_status[spec_value] += 1
        row_evidence = evidence(spec, index)
        allowed = allowed_statuses(row_evidence)
        for side, value in (("ledger", ledger_value), ("spec", spec_value)):
            if value not in STATUSES:
                errors.append(f"{card_id}: invalid {side} {LEDGER_COLUMN} {value!r}")
            elif value not in allowed:
                errors.append(
                    f"{card_id}: {side} says {value}; the source certifies "
                    f"{row_evidence['certified']} (allowed: {', '.join(allowed)})"
                )
        if ledger_value != spec_value:
            target = target_status(row_evidence, ledger_value, spec_value)
            plan.append(
                {
                    "card_id": card_id,
                    "ledger": ledger_value,
                    "spec": spec_value,
                    "certified": row_evidence["certified"],
                    "target": target,
                }
            )
            errors.append(
                f"{card_id}: ledger says {ledger_value} and spec says {spec_value}; "
                f"both should be {target}"
            )

    return {
        "base_ledger_rows": len(ledger_rows),
        "spec_records": len(specs),
        "ledger_by_status": dict(sorted(ledger_by_status.items())),
        "spec_by_status": dict(sorted(spec_by_status.items())),
        "codes": {
            "defined_cards": len(index.defined),
            "cards_with_owning_tests": sum(
                1 for card_id in index.defined if card_id in index.tested
            ),
        },
        "disagreements": len(plan),
        "official_verification": "not checked here; #115 owns docs/card-catalog-ae-audit.csv",
        "plan": plan,
        "errors": errors,
    }


# --- self-test (the unit-test suite for this check; tests/ may not change) ---


def _fixture_spec(card_id: str, status: str, implementation: str) -> dict:
    return {
        "card_id": card_id,
        "review": {"status": status, "implementation_status": implementation},
    }


def _fixture_index(defined=(), tested=()) -> SourceIndex:
    source = SourceIndex.__new__(SourceIndex)
    source.defined = defaultdict(list, {card_id: ["src/cards/x.rs"] for card_id in defined})
    source.tested = defaultdict(list, {card_id: ["tests/x.rs::fixture"] for card_id in tested})
    return source


def self_test() -> list[str]:
    """Rule fixtures for the reconciliation logic.  Returns failure messages."""
    failures: list[str] = []

    def eq(label: str, got, want) -> None:
        if got != want:
            failures.append(f"{label}: got {got!r}, want {want!r}")

    # Evidence.
    eq(
        "no definition",
        evidence(_fixture_spec("A001", "bga_checked", "not_started"), _fixture_index())["certified"],
        "not_started",
    )
    row = evidence(_fixture_spec("A001", "bga_checked", "implemented"), _fixture_index(["A001"]))
    eq("definition only", row["certified"], "implemented")
    eq("definition only disallows tested", "tested" in allowed_statuses(row), False)
    row = evidence(
        _fixture_spec("A001", "bga_checked", "tested"), _fixture_index(["A001"], ["A001"])
    )
    eq("owning test", row["certified"], "tested")
    eq("owning test allows tested", "tested" in allowed_statuses(row), True)
    eq(
        "held record without definition",
        allowed_statuses(evidence(_fixture_spec("A002", "needs_resolution", "in_progress"), _fixture_index())),
        ("not_started",),
    )

    # Reconciliation.
    row = evidence(_fixture_spec("A001", "bga_checked", "tested"), _fixture_index(["A001"]))
    eq("overclaim is lowered", target_status(row, "tested", "tested"), "implemented")
    row = evidence(
        _fixture_spec("A001", "needs_resolution", "in_progress"),
        _fixture_index(["A001"], ["A001"]),
    )
    eq("held record is propagated", target_status(row, "not_started", "in_progress"), "in_progress")
    eq(
        "held record never outranks the code",
        target_status(evidence(_fixture_spec("A001", "needs_resolution", "in_progress"), _fixture_index()), "not_started", "in_progress"),
        "not_started",
    )
    row = evidence(_fixture_spec("A001", "bga_checked", "not_started"), _fixture_index(["A001"]))
    eq("agreeing records are left alone", target_status(row, "not_started", "not_started"), "not_started")

    # Report shape.
    def report(ledger, specs, index):
        return check(ledger_rows=ledger, specs=specs, index=index, expected_rows=None)

    clean = report(
        [{"card_id": "A001", "implementation_status": "implemented"}],
        {"A001": _fixture_spec("A001", "bga_checked", "implemented")},
        _fixture_index(["A001"]),
    )
    eq("agreeing pair passes", clean["errors"], [])
    eq("counting", clean["ledger_by_status"], {"implemented": 1})

    split = report(
        [{"card_id": "A001", "implementation_status": "not_started"}],
        {"A001": _fixture_spec("A001", "bga_checked", "tested")},
        _fixture_index(["A001"], ["A001"]),
    )
    eq("disagreement is counted", split["disagreements"], 1)
    eq("disagreement target", split["plan"][0]["target"], "tested")
    eq("disagreement is an error", len(split["errors"]), 1)

    unknown = report(
        [{"card_id": "A001", "implementation_status": "done"}],
        {"A001": _fixture_spec("A001", "bga_checked", "done")},
        _fixture_index(["A001"]),
    )
    eq("unknown status", any("invalid spec implementation_status" in error for error in unknown["errors"]), True)

    missing = report(
        [
            {"card_id": "A001", "implementation_status": "not_started"},
            {"card_id": "A002", "implementation_status": "not_started"},
        ],
        {"A001": _fixture_spec("A001", "bga_checked", "not_started")},
        _fixture_index(),
    )
    eq("id coverage", any("disagree on ids" in error for error in missing["errors"]), True)

    # Scanning: cfg(test) items and comments do not define a card; a test body
    # that merely mentions an id does not own it.
    code = (
        'pub fn cards() -> Vec<&str> { vec!["A001"] }\n'
        "#[cfg(test)]\n"
        "mod tests {\n    #[test]\n"
        '    fn a002_counts() { let _ = "A002"; }\n}\n'
        '// "A003" is a comment\n'
    )
    eq("production excludes cfg(test)", "A002" not in production_code(code), True)
    eq("production excludes comments", "A003" not in production_code(code), True)
    eq("production keeps definitions", "A001" in production_code(code), True)
    eq("test item names", test_names(code), ["a002_counts"])
    eq(
        "mentions are not owners",
        test_names('#[test]\nfn harvest_counts_cards() { let _ = "C006"; }'),
        ["harvest_counts_cards"],
    )
    return failures


# --- CLI --------------------------------------------------------------------


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Check card implementation-status consistency (Issue #202)."
    )
    parser.add_argument("--json", action="store_true", help="print the report as JSON")
    parser.add_argument("--plan", action="store_true", help="print only the required edits")
    parser.add_argument("--self-test", action="store_true", help="run the rule fixtures")
    args = parser.parse_args(argv)
    if args.self_test:
        failures = self_test()
        for failure in failures:
            print(f"self-test failed: {failure}", file=sys.stderr)
        print(json.dumps({"self_test": "failed" if failures else "ok", "failures": failures}, ensure_ascii=False))
        return int(bool(failures))
    try:
        report = check()
    except (OSError, KeyError, ValueError, ImportError) as error:
        print(f"card status consistency check failed: {error}", file=sys.stderr)
        return 1
    if args.plan:
        print(json.dumps(report["plan"], ensure_ascii=False, indent=2))
    elif args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(
            json.dumps(
                {key: value for key, value in report.items() if key != "plan"},
                ensure_ascii=False,
                indent=2,
            )
        )
    return int(bool(report["errors"]))


if __name__ == "__main__":
    sys.exit(main())
