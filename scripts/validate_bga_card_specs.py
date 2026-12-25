#!/usr/bin/env python3
"""Check the BGA reference base ledger and per-card spec snapshots.

Stdlib-only contract smoke test for Issue #202.  It does **not** certify BGA
semantics, full JSON Schema validation, Rust engine coverage, or official-source
verification.  It checks that:

* ``data/bga-card-base-ledger.csv`` keeps all 840 existing card ids and agrees
  with ``docs/card-catalog-ae-preliminary.csv`` on id, name and card type;
* every per-card spec in ``data/bga-card-specs/`` points at a ledger id and
  agrees with the base ledger on identity, play action, BGA status, cost and printed points;
* every spec's test-case references exist in ``data/bga-card-tests/``;
* structured ``play.cost_expr`` values match the closed V08 schema and have
  ordered, non-overlapping round bands;
* ``bga_checked`` specs have resolved play fields, effects, a known destination,
  at least one reference and no unresolved fields;
* ``post_play.destination == "left_neighbor_hand"`` appears only on the per-deck
  traveling cards 001-009 (official Appendix) and never on a card numbered 010
  or higher (Issue #715), and no test contract asserts a ``post_play`` value
  that contradicts its spec;
* coverage is reported in separate buckets (base ledger / specs / BGA checked /
  tests) so that "record exists" is never confused with "card is ready";
* the ledger and the spec agree on ``implementation_status`` and that value is
  supported by the Rust source (``check_bga_card_status_consistency.py``).
"""
from __future__ import annotations

from collections import Counter
import csv
import json
from pathlib import Path
import re
import sys

from check_bga_card_status_consistency import check as check_implementation_status
from validate_json_schema import validate as validate_schema

ROOT = Path(__file__).resolve().parents[1]
LEDGER = ROOT / "docs" / "card-catalog-ae-preliminary.csv"
BASE = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS = ROOT / "data" / "bga-card-specs"
TESTS = ROOT / "data" / "bga-card-tests"
RUST_SCENARIOS = ROOT / "tests" / "card_scenarios"
SPEC_SCHEMA = ROOT / "schemas" / "bga-card-spec.schema.json"
TEST_SCHEMA = ROOT / "schemas" / "bga-card-test.schema.json"
KINDS = {"小進歩": "minor_improvement", "職業": "occupation"}
GOODS = {"food", "wood", "clay", "stone", "reed", "grain", "vegetable"}
STATUSES = {"inventory_only", "partial", "bga_checked", "needs_resolution", "blocked"}
ACTIONS = {"occupation", "minor_improvement", "major_improvement", "special", "unknown"}
RULEBOOK = "https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf"
# deck A-D card-number eligibility rule from the official Consul Dirigens rules
ELIGIBILITY_RANGES = [
    (1, 84, "yes", "yes", "yes"),
    (85, 126, "yes", "yes", "yes"),
    (127, 147, "no", "yes", "yes"),
    (148, 168, "no", "no", "yes"),
]
DECKS_WITH_RULE = {"A", "B", "C", "D"}
# Only arrow-marked minor improvements 001-009 pass left (Appendix; #715).
TRAVELING_MAX_NUMBER = 9
REQUIRED = {
    "schema_version",
    "card_id",
    "identity",
    "bga",
    "play",
    "effects",
    "post_play",
    "review",
}



def load_rust_scenario_cards() -> set[str]:
    """Return card IDs covered by executable Rust scenario tests in tests/card_scenarios/."""
    covered: set[str] = set()
    if not RUST_SCENARIOS.exists():
        return covered
    for path in sorted(RUST_SCENARIOS.glob("band_*.rs")):
        text = path.read_text(encoding="utf-8")
        for match in re.finditer(r"^\s*fn\s+([a-e]\d{3})_", text, re.MULTILINE):
            covered.add(match.group(1).upper())
    return covered


def expected_kind(card_type: str) -> str:
    return KINDS.get(card_type, "multi_type")


def validate_cost_expr_rounds(expr: dict, card_id: str, path: str = "play.cost_expr") -> None:
    """Reject ambiguous round tables after their recursive shape passed schema validation."""
    expr_type = expr["type"]
    if expr_type in ("all_of", "one_of"):
        children = expr["items"] if expr_type == "all_of" else expr["options"]
        for index, child in enumerate(children):
            validate_cost_expr_rounds(child, card_id, f"{path}.{expr_type}[{index}]")
    elif expr_type == "by_round":
        previous_max = 0
        for index, band in enumerate(expr["bands"]):
            minimum = band["min_round"]
            maximum = band["max_round"]
            band_path = f"{path}.bands[{index}]"
            if minimum > maximum:
                raise ValueError(f"{card_id}: {band_path} has min_round greater than max_round")
            if minimum <= previous_max:
                raise ValueError(f"{card_id}: {band_path} is overlapping or out of round order")
            previous_max = maximum
            validate_cost_expr_rounds(band["cost"], card_id, f"{band_path}.cost")


def load_base() -> tuple[list[dict], list[str]]:
    errors: list[str] = []
    if not BASE.exists():
        return [], ["base ledger is missing: data/bga-card-base-ledger.csv"]
    with BASE.open(encoding="utf-8-sig", newline="") as handle:
        rows = list(csv.DictReader(handle))
    ids = [row.get("card_id", "") for row in rows]
    if len(rows) != 840:
        errors.append(f"base ledger must hold 840 rows, found {len(rows)}")
    if len(set(ids)) != len(ids):
        errors.append("base ledger contains duplicate card ids")
    for row in rows:
        card_id = row.get("card_id", "")
        if not re.fullmatch(r"[A-E]\d{3}", card_id):
            errors.append(f"base ledger row has invalid id {card_id!r}")
            continue
        if row.get("kind") not in ("occupation", "minor_improvement", "multi_type"):
            errors.append(f"{card_id}: invalid kind {row.get('kind')!r}")
        if row.get("action") not in ACTIONS:
            errors.append(f"{card_id}: invalid action {row.get('action')!r}")
        for field in ("bga_listed", "bga_playable", "bga_unimplemented", "ban", "base_2016"):
            if row.get(field) not in ("yes", "no", "unknown", "none", "weak", "strong"):
                errors.append(f"{card_id}: invalid {field} {row.get(field)!r}")
        for field in ("eligible_2", "eligible_3", "eligible_4"):
            if row.get(field) not in ("yes", "no", "unknown"):
                errors.append(f"{card_id}: invalid {field} {row.get(field)!r}")
        cost = row.get("cost", "")
        if cost not in ("none", "unknown"):
            for part in cost.split(";"):
                match = re.fullmatch(r"([a-z_]+):(\d+)", part)
                if not match or match.group(1) not in GOODS:
                    errors.append(f"{card_id}: invalid cost {cost!r}")
                    break
        points = row.get("printed_points", "")
        if points != "unknown" and not re.fullmatch(r"-?\d+", points):
            errors.append(f"{card_id}: invalid printed_points {points!r}")
        if row.get("review_status") not in STATUSES:
            errors.append(f"{card_id}: invalid review_status {row.get('review_status')!r}")
        basis = row.get("eligibility_basis", "")
        if basis not in ("consul_dirigens_rule", "printed_card", "unknown", ""):
            errors.append(f"{card_id}: invalid eligibility_basis {basis!r}")
        if basis == "consul_dirigens_rule":
            if row.get("eligibility_source_url") != RULEBOOK:
                errors.append(f"{card_id}: rule-based eligibility lacks the rulebook URL")
            expected = next(
                (
                    (two, three, four)
                    for first, last, two, three, four in ELIGIBILITY_RANGES
                    if first <= int(card_id[1:]) <= last
                ),
                None,
            )
            if expected and (
                row.get("eligible_2"),
                row.get("eligible_3"),
                row.get("eligible_4"),
            ) != expected:
                errors.append(f"{card_id}: eligibility disagrees with the card-number rule")
        elif basis == "printed_card" and card_id[0] not in DECKS_WITH_RULE:
            source = row.get("eligibility_source_url", "")
            if not source.startswith("https://") or any(
                row.get(f"eligible_{n}") not in ("yes", "no") for n in (2, 3, 4)
            ):
                errors.append(f"{card_id}: printed eligibility requires a source and a value for every player count")
        elif card_id[0] in DECKS_WITH_RULE:
            errors.append(f"{card_id}: A-D row has no eligibility basis")
        if row.get("bga_listed") == "yes" and not row.get("source_url", "").startswith(
            "https://agricola.cloudfree.jp/"
        ):
            errors.append(f"{card_id}: BGA-listed row lacks a wiki source URL")
    return rows, errors


def run() -> int:
    errors: list[str] = []
    with LEDGER.open(encoding="utf-8-sig", newline="") as handle:
        ledger_rows = list(csv.DictReader(handle))
    ids = [row["card_id"] for row in ledger_rows]
    if len(ledger_rows) != 840 or len(set(ids)) != 840:
        errors.append("existing primary ledger is not 840 unique IDs")
    ledger = {row["card_id"]: row for row in ledger_rows}

    base_rows, base_errors = load_base()
    errors.extend(base_errors)
    base = {row["card_id"]: row for row in base_rows if row.get("card_id")}
    if base and set(base) != set(ledger):
        missing = sorted(set(ledger) - set(base))
        extra = sorted(set(base) - set(ledger))
        errors.append(f"base ledger ids differ from primary ledger (missing={missing}, extra={extra})")
    for card_id, row in base.items():
        ref = ledger.get(card_id)
        if not ref:
            continue
        if row["name_ja"] != ref["name_ja"]:
            errors.append(f"{card_id}: base ledger Japanese name differs from primary ledger")
        if ref["name_en"] and row["name_en"] != ref["name_en"]:
            errors.append(f"{card_id}: base ledger English name differs from primary ledger")
        if row["kind"] != expected_kind(ref["card_type"]):
            errors.append(f"{card_id}: base ledger kind differs from primary ledger")

    test_schema = json.loads(TEST_SCHEMA.read_text(encoding="utf-8"))
    spec_schema = json.loads(SPEC_SCHEMA.read_text(encoding="utf-8"))
    rust_scenario_cards = load_rust_scenario_cards()
    test_cases: dict[str, set[str]] = {}
    test_destinations: list[tuple[str, str, str]] = []
    for path in sorted(TESTS.glob("*.json")):
        try:
            item = json.loads(path.read_text(encoding="utf-8"))
            schema_errors = validate_schema(item, test_schema)
            if schema_errors:
                raise ValueError("schema: " + "; ".join(schema_errors))
            card_id = item["card_id"]
            cases = item["cases"]
            if item["schema_version"] != 1 or path.stem != card_id or card_id not in ledger:
                raise ValueError("invalid test ID / version / path")
            if not isinstance(cases, list) or not cases:
                raise ValueError("test cases missing")
            names = [case["id"] for case in cases]
            if len(names) != len(set(names)):
                raise ValueError("duplicate test case ID")
            for case in cases:
                if not all(key in case for key in ("scope", "setup", "action", "expected")):
                    raise ValueError("incomplete test case")
                if case["scope"] not in (
                    "effect_only",
                    "legal_play",
                    "integration",
                    "saved_replay",
                    "privacy",
                ):
                    raise ValueError(f"unknown test scope {case['scope']!r}")
                expected = case["expected"]
                if "post_play" in expected:
                    if not isinstance(expected["post_play"], str):
                        raise ValueError(f"{case['id']}: expected.post_play must be a string")
                    test_destinations.append((card_id, case["id"], expected["post_play"]))
            test_cases[card_id] = set(names)
        except (ValueError, KeyError, TypeError, json.JSONDecodeError) as exc:
            errors.append(f"{path}: {exc}")

    statuses: Counter[str] = Counter()
    implemented: Counter[str] = Counter()
    counted_ids: set[str] = set()
    specs_by_id: dict[str, dict] = {}
    for path in sorted(SPECS.glob("*.json")):
        try:
            item = json.loads(path.read_text(encoding="utf-8"))
            schema_errors = validate_schema(item, spec_schema)
            if schema_errors:
                raise ValueError("schema: " + "; ".join(schema_errors))
            missing = REQUIRED - item.keys()
            if missing:
                raise ValueError(f"missing keys: {sorted(missing)}")
            card_id = item["card_id"]
            if path.stem != card_id or card_id not in ledger or card_id in counted_ids:
                raise ValueError("invalid / duplicate spec card ID")
            if item["schema_version"] != 1:
                raise ValueError("unsupported spec version")
            ref = ledger[card_id]
            base_row = base.get(card_id)
            if base_row is None:
                raise ValueError("card is missing from the base ledger")
            if item["identity"]["name_ja"] != ref["name_ja"]:
                raise ValueError("Japanese name differs from ledger")
            if ref["name_en"] and item["identity"]["name_en"] != ref["name_en"]:
                raise ValueError("English name differs from ledger")
            if item["identity"]["kind"] != expected_kind(ref["card_type"]):
                raise ValueError("card type differs from ledger")
            bga = item["bga"]
            if any(str(i) not in bga["eligibility"] for i in (2, 3, 4)):
                raise ValueError("player eligibility is incomplete")
            if any(v not in ("yes", "no", "unknown") for v in bga["eligibility"].values()):
                raise ValueError("invalid eligibility")
            if bga["listed"] != base_row["bga_listed"]:
                raise ValueError("bga.listed differs from the base ledger")
            if bga["playable"] != base_row["bga_playable"]:
                raise ValueError("bga.playable differs from the base ledger")
            if bga["ban_status"] != base_row["ban"]:
                raise ValueError("bga.ban_status differs from the base ledger")
            if bga["base_2016"] != base_row["base_2016"]:
                raise ValueError("bga.base_2016 differs from the base ledger")
            play = item["play"]
            if base_row["action"] != "unknown" and play["action"] != base_row["action"]:
                raise ValueError("play.action differs from the base ledger")
            cost_expr = play.get("cost_expr")
            if cost_expr is not None:
                validate_cost_expr_rounds(cost_expr, card_id)
            if play["printed_points"] is not None and str(play["printed_points"]) != base_row["printed_points"]:
                raise ValueError("printed_points differs from the base ledger")
            if play["cost"] is not None:
                if base_row["cost"] == "none":
                    # Free card: spec cost must be empty list
                    if play["cost"] != []:
                        raise ValueError("cost differs from the base ledger")
                elif base_row["cost"] != "unknown":
                    # Paid card: compare costs as before
                    base_cost = sorted(
                        part.split(":")[0] + ":" + part.split(":")[1]
                        for part in base_row["cost"].split(";")
                    )
                    spec_cost = sorted(
                        f"{entry['good']}:{entry['amount']}" for entry in play["cost"]
                    )
                    if base_cost != spec_cost:
                        raise ValueError("cost differs from the base ledger")
            # base_row["cost"] == "unknown": skip validation (preserve existing behavior)
            destination = item["post_play"]["destination"]
            if destination == "left_neighbor_hand" and int(card_id[1:]) > TRAVELING_MAX_NUMBER:
                raise ValueError(
                    "post_play.destination left_neighbor_hand is reserved for the traveling "
                    f"cards 001-{TRAVELING_MAX_NUMBER:03d}; cards numbered 010+ stay in the "
                    "played area (official Appendix; Issue #715)"
                )
            review = item["review"]
            status = review["status"]
            if status not in STATUSES:
                raise ValueError("unknown review status")
            cases = set(review["test_case_ids"])
            has_rust_scenarios = card_id in rust_scenario_cards
            if card_id in test_cases:
                if not cases.issubset(test_cases[card_id]):
                    raise ValueError("test case references are not present")
                unreferenced = sorted(test_cases[card_id] - cases)
                if unreferenced:
                    raise ValueError(
                        "unreferenced test cases in test file: " + ", ".join(unreferenced)
                    )
            elif not has_rust_scenarios:
                if cases:
                    raise ValueError("test case references are not present")
            if status == "bga_checked":
                # play.cost may stay null only when cost_expr carries the whole cost.
                # A card that still lists an "alternative cost" has no known base cost
                # and must stay fail closed.
                unresolved_cost = (
                    play["cost"] is None
                    and (
                        play.get("cost_expr") is None
                        or play.get("alternative_cost_notes") is not None
                    )
                )
                unresolved_other_play_field = any(
                    play[key] is None for key in ("prerequisites", "printed_points")
                )
                if unresolved_cost or unresolved_other_play_field:
                    raise ValueError("BGA checked card has unresolved play fields")
                if item["effects"] is None or item["post_play"]["destination"] == "unknown":
                    raise ValueError("BGA checked card has unresolved effect/destination")
                if not bga["references"] or review["unresolved_fields"] or (not cases and not has_rust_scenarios):
                    raise ValueError("BGA checked card lacks evidence/tests")
            counted_ids.add(card_id)
            specs_by_id[card_id] = item
            statuses[status] += 1
            implemented[review.get("implementation_status", "not_started")] += 1
        except (ValueError, KeyError, TypeError, json.JSONDecodeError) as exc:
            errors.append(f"{path}: {exc}")

    for card_id in set(test_cases) - counted_ids:
        errors.append(f"test cases without spec: {card_id}")

    # Check explicit destinations even for cards still awaiting review (B022, #715).
    for card_id, case_id, expected_destination in test_destinations:
        spec = specs_by_id.get(card_id)
        if spec is None:
            continue
        destination = spec["post_play"]["destination"]
        if expected_destination != destination:
            errors.append(
                f"{card_id}: test case {case_id} expects post_play {expected_destination!r} "
                f"but the spec records {destination!r}"
            )

    # The two records of a card's implementation state must agree with each other
    # and with the Rust source (Issue #202, docs/rust-effect-migration.md).  This
    # is a source-consistency check only: official verification (#115) and the
    # distributable pool are not evaluated here.
    implementation = check_implementation_status(base_rows, specs_by_id)
    errors.extend(implementation["errors"])

    base_status = Counter(row.get("review_status", "") for row in base_rows)
    base_eligible4 = Counter(row.get("eligible_4", "") for row in base_rows)
    base_eligible_basis = Counter(row.get("eligibility_basis", "") for row in base_rows)
    output = {
        "primary_ledger_ids": len(ledger),
        "base_ledger_rows": len(base_rows),
        "base_by_review": dict(sorted(base_status.items())),
        "base_bga_listed": sum(1 for row in base_rows if row.get("bga_listed") == "yes"),
        "base_eligible_4": dict(sorted(base_eligible4.items())),
        "base_eligibility_basis": dict(sorted(base_eligible_basis.items())),
        "base_bga_unimplemented": sum(
            1 for row in base_rows if row.get("bga_unimplemented") == "yes"
        ),
        "spec_records": len(counted_ids),
        "without_spec": len(ledger) - len(counted_ids),
        "spec_by_review": dict(sorted(statuses.items())),
        "spec_by_implementation": dict(sorted(implemented.items())),
        "implementation_status_disagreements": implementation["disagreements"],
        "cards_with_test_contracts": len(test_cases),
        "cards_with_rust_scenarios": len(rust_scenario_cards),
        "official_verified_cards": "count separately using the official audit ledger",
        "errors": errors,
    }
    print(json.dumps(output, ensure_ascii=False, indent=2))
    return int(bool(errors))



# ATELIER-DIAG-BEGIN (temporary: remove before merge)
def _atelier_rust_diag() -> None:
    """Stream `cargo test --lib` failures as workflow annotations (CI only).

    Skipped when this script is launched from a unit test (parent process is
    python), so the JSON gate output stays parseable there.
    """
    import os
    import pathlib as _pathlib
    import subprocess

    if os.environ.get("GITHUB_ACTIONS") != "true":
        return
    try:
        parent = _pathlib.Path(f"/proc/{os.getppid()}/comm").read_text().strip()
    except OSError:
        parent = ""
    if parent.startswith("python"):
        return
    env = dict(os.environ)
    env["CARGO_TERM_COLOR"] = "never"
    proc = subprocess.Popen(
        [
            "cargo",
            "test",
            "--lib",
            "--profile",
            "ci-test-unit",
            "--",
            "--test-threads=8",
        ],
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        env=env,
        bufsize=1,
    )
    if proc.stdout is None:
        return
    for raw in proc.stdout:
        line = raw.rstrip()
        low = line.lower()
        if (
            "panicked at" in low
            or low.startswith("failures:")
            or low.startswith("test result:")
            or low.startswith("---- ")
            or low.startswith("thread '")
            or low.startswith("assertion")
            or low.startswith("left:")
            or low.startswith("right:")
            or "error[" in low
        ):
            text_out = line[:1500].replace("%", "%25").replace("\r", "%0D")
            print(f"::error title=atelier-diag::{text_out}", flush=True)
    proc.wait()
    print(f"::error title=atelier-diag::exit={proc.returncode}", flush=True)


_atelier_rust_diag()
# ATELIER-DIAG-END

if __name__ == "__main__":
    sys.exit(run())
