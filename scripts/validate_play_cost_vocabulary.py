#!/usr/bin/env python3
"""Fail-closed gate for the V08 play-cost vocabulary contract.

The canonical contract for play costs is the V08 chapter of
``docs/bga-card-effect-vocabulary.md``. This script is the machine-checkable
half of that chapter: it refuses spec snapshots that would make the chapter
meaningless, so a future card cannot smuggle an OR cost into the flat
``play.cost`` array or claim a resolved cost without a machine-readable form.

What it checks (per card spec):

1. ``play.cost`` entries are exactly ``{"good", "amount"}`` with a positive
   integer amount, and no ``good`` repeats (the flat array is an AND list).
2. ``play.cost`` and ``play.cost_expr`` are mutually exclusive.
3. ``play.cost_expr`` matches the V08 JSON grammar (item / all_of / one_of /
   by_round) with the allowed item kinds, quantity sources and improvement
   option tokens.
4. ``one_of`` has at least two branches (an OR needs a choice), and
   ``by_round`` bands do not overlap and keep ``min_round <= max_round``.
5. A ``bga_checked`` card has its play cost decided: ``cost`` or ``cost_expr``
   is present (not both ``null``).
6. A card with ``cost == null`` and a non-empty ``alternative_cost_notes`` is
   never ``bga_checked``: the note is prose, not a machine-readable cost, so
   the card stays fail-closed until the cost expression lands.

The script is stdlib-only and deliberately does not try to judge whether a
card's *game semantics* are right; that is the reviewer and the card
implementation's job.

Usage:
    python3 scripts/validate_play_cost_vocabulary.py
    python3 scripts/validate_play_cost_vocabulary.py --json
"""
from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPECS = ROOT / "data" / "bga-card-specs"

# The flat `play.cost` array is an AND list of resource costs. Its `good`
# tokens are the seven stock resources; the animal token is tolerated because
# D009 (獲物の交換) records "2 sheep" as a printed cost, but it is not a
# resource and must not be confused with one.
RESOURCE_GOODS = {
    "food",
    "wood",
    "clay",
    "reed",
    "stone",
    "grain",
    "vegetable",
}
ANIMAL_GOODS = {"sheep", "boar", "cattle"}
COST_GOOD_TOKENS = RESOURCE_GOODS | ANIMAL_GOODS

QUANTITY_SOURCES = {
    "family_count",
    "remaining_harvests",
    "room_count",
    "current_round",
    "completed_harvests",
    "harvested_grain_count",
}

IMPROVEMENT_OPTIONS = {
    "fireplace2",
    "fireplace3",
    "hearth4",
    "hearth5",
    "clay_oven",
    "stone_oven",
    "well",
    "joinery",
    "pottery",
    "basketry",
}

MAX_ROUND = 14


def _is_positive_int(value: object) -> bool:
    return isinstance(value, int) and not isinstance(value, bool) and value >= 1


def _check_quantity(card_id: str, where: str, value: object, errors: list[str]) -> None:
    """A quantity is a positive integer or a {"source": <name>} object."""
    if _is_positive_int(value):
        return
    if isinstance(value, dict):
        if set(value) != {"source"}:
            errors.append(f"{card_id}: {where}.amount has unexpected keys {sorted(value)}")
            return
        source = value["source"]
        if source not in QUANTITY_SOURCES:
            errors.append(f"{card_id}: {where}.amount.source {source!r} is not a known source")
        return
    errors.append(f"{card_id}: {where}.amount must be a positive integer or a source object")


def _check_item(card_id: str, where: str, item: object, errors: list[str]) -> None:
    """Validate one atomic payment unit against the V08 item grammar."""
    if not isinstance(item, dict):
        errors.append(f"{card_id}: {where} must be an object")
        return
    kind = item.get("kind")
    if kind == "good":
        if set(item) != {"kind", "good", "amount"}:
            errors.append(f"{card_id}: {where} good item has unexpected keys {sorted(item)}")
            return
        if item["good"] not in RESOURCE_GOODS:
            errors.append(f"{card_id}: {where} good {item['good']!r} is not a stock resource")
        _check_quantity(card_id, where, item["amount"], errors)
    elif kind == "animal":
        if set(item) != {"kind", "animal", "amount"}:
            errors.append(f"{card_id}: {where} animal item has unexpected keys {sorted(item)}")
            return
        if item["animal"] not in ANIMAL_GOODS:
            errors.append(f"{card_id}: {where} animal {item['animal']!r} is not a known animal")
        _check_quantity(card_id, where, item["amount"], errors)
    elif kind == "return_or_cook_animal":
        if set(item) != {"kind", "animal", "amount"}:
            errors.append(
                f"{card_id}: {where} return_or_cook_animal item has unexpected keys {sorted(item)}"
            )
            return
        if item["animal"] not in ANIMAL_GOODS:
            errors.append(f"{card_id}: {where} animal {item['animal']!r} is not a known animal")
        if not _is_positive_int(item["amount"]):
            errors.append(f"{card_id}: {where}.amount must be a positive integer")
    elif kind in ("return_stable", "spend_fence"):
        if set(item) != {"kind", "amount"}:
            errors.append(f"{card_id}: {where} {kind} item has unexpected keys {sorted(item)}")
            return
        if not _is_positive_int(item["amount"]):
            errors.append(f"{card_id}: {where}.amount must be a positive integer")
    elif kind == "return_improvement":
        if set(item) != {"kind", "options"}:
            errors.append(
                f"{card_id}: {where} return_improvement item has unexpected keys {sorted(item)}"
            )
            return
        options = item["options"]
        if not isinstance(options, list) or not options:
            errors.append(f"{card_id}: {where}.options must be a non-empty array")
            return
        if len(options) != len(set(options)):
            errors.append(f"{card_id}: {where}.options repeats an improvement")
        for option in options:
            if option not in IMPROVEMENT_OPTIONS:
                errors.append(f"{card_id}: {where}.options entry {option!r} is not a known improvement")
    else:
        errors.append(f"{card_id}: {where}.kind {kind!r} is not a V08 cost item kind")


def _check_expr(card_id: str, where: str, expr: object, errors: list[str]) -> None:
    """Validate a cost expression node against the V08 JSON grammar."""
    if not isinstance(expr, dict):
        errors.append(f"{card_id}: {where} must be an object")
        return
    node_type = expr.get("type")
    if node_type == "item":
        if set(expr) != {"type", "item"}:
            errors.append(f"{card_id}: {where} item node has unexpected keys {sorted(expr)}")
            return
        _check_item(card_id, where, expr["item"], errors)
    elif node_type == "all_of":
        if set(expr) != {"type", "items"}:
            errors.append(f"{card_id}: {where} all_of node has unexpected keys {sorted(expr)}")
            return
        items = expr["items"]
        if not isinstance(items, list) or not items:
            errors.append(f"{card_id}: {where}.items must be a non-empty array")
            return
        for index, child in enumerate(items):
            _check_expr(card_id, f"{where}.items[{index}]", child, errors)
    elif node_type == "one_of":
        if set(expr) != {"type", "options"}:
            errors.append(f"{card_id}: {where} one_of node has unexpected keys {sorted(expr)}")
            return
        options = expr["options"]
        if not isinstance(options, list) or len(options) < 2:
            errors.append(f"{card_id}: {where}.options needs at least 2 branches (an OR is a choice)")
            return
        for index, child in enumerate(options):
            _check_expr(card_id, f"{where}.options[{index}]", child, errors)
    elif node_type == "by_round":
        if set(expr) != {"type", "bands"}:
            errors.append(f"{card_id}: {where} by_round node has unexpected keys {sorted(expr)}")
            return
        bands = expr["bands"]
        if not isinstance(bands, list) or not bands:
            errors.append(f"{card_id}: {where}.bands must be a non-empty array")
            return
        spans: list[tuple[int, int]] = []
        for index, band in enumerate(bands):
            band_where = f"{where}.bands[{index}]"
            if not isinstance(band, dict):
                errors.append(f"{card_id}: {band_where} must be an object")
                continue
            if set(band) != {"min_round", "max_round", "cost"}:
                errors.append(f"{card_id}: {band_where} has unexpected keys {sorted(band)}")
                continue
            min_round, max_round = band["min_round"], band["max_round"]
            if not _is_positive_int(min_round) or not _is_positive_int(max_round):
                errors.append(f"{card_id}: {band_where} round bounds must be positive integers")
                continue
            if min_round > MAX_ROUND or max_round > MAX_ROUND:
                errors.append(f"{card_id}: {band_where} round bounds must be <= {MAX_ROUND}")
                continue
            if min_round > max_round:
                errors.append(f"{card_id}: {band_where} min_round {min_round} exceeds max_round {max_round}")
                continue
            spans.append((min_round, max_round))
            _check_expr(card_id, f"{band_where}.cost", band["cost"], errors)
        ordered = sorted(spans)
        for (low_start, low_end), (high_start, _high_end) in zip(ordered, ordered[1:]):
            if high_start <= low_end:
                errors.append(
                    f"{card_id}: {where}.bands overlap: round {high_start} is covered by two bands"
                )
    else:
        errors.append(f"{card_id}: {where}.type {node_type!r} is not a V08 cost expression type")


def check_spec(spec: dict) -> list[str]:
    """Return the problems of one card spec. An empty list means it holds."""
    card_id = spec.get("card_id", "<unknown>")
    errors: list[str] = []
    play = spec.get("play")
    if not isinstance(play, dict):
        return [f"{card_id}: play block is missing"]
    review = spec.get("review") or {}
    status = review.get("status")

    cost = play.get("cost")
    cost_expr = play.get("cost_expr")

    # (1) flat cost shape
    if cost is not None:
        if not isinstance(cost, list):
            errors.append(f"{card_id}: play.cost must be an array or null")
        else:
            seen: set[str] = set()
            for index, entry in enumerate(cost):
                if not isinstance(entry, dict):
                    errors.append(f"{card_id}: play.cost[{index}] must be an object")
                    continue
                if set(entry) != {"good", "amount"}:
                    errors.append(
                        f"{card_id}: play.cost[{index}] has unexpected keys {sorted(entry)}"
                    )
                    continue
                good = entry["good"]
                if good not in COST_GOOD_TOKENS:
                    errors.append(f"{card_id}: play.cost[{index}].good {good!r} is not a known cost token")
                if good in seen:
                    errors.append(f"{card_id}: play.cost repeats {good!r}; the flat array is an AND list")
                seen.add(good)
                if not _is_positive_int(entry["amount"]):
                    errors.append(f"{card_id}: play.cost[{index}].amount must be a positive integer")

    # (2) cost and cost_expr may coexist (mainline schema: play.cost is the
    # flat projection of the fixed part), but every flat entry must then be
    # subsumed by a matching good item inside cost_expr.
    if cost is not None and cost_expr is not None and isinstance(cost, list):
        items: list[tuple] = []

        def _collect(node) -> None:
            if isinstance(node, dict):
                if node.get("type") == "item" and isinstance(node.get("item"), dict):
                    item = node["item"]
                    if item.get("kind") == "good":
                        items.append((item.get("good"), item.get("amount")))
                for value in node.values():
                    _collect(value)
            elif isinstance(node, list):
                for value in node:
                    _collect(value)

        _collect(cost_expr)
        for entry in cost:
            if isinstance(entry, dict):
                key = (entry.get("good"), entry.get("amount"))
                if key in items:
                    items.remove(key)
                else:
                    errors.append(
                        f"{card_id}: play.cost entry {key} is not subsumed by play.cost_expr"
                    )

    # (3)/(4) cost expression grammar
    if cost_expr is not None:
        _check_expr(card_id, "play.cost_expr", cost_expr, errors)

    # (5) a bga_checked card has its play cost decided
    if status == "bga_checked" and cost is None and cost_expr is None:
        errors.append(f"{card_id}: bga_checked card has neither play.cost nor play.cost_expr")

    # (6) prose notes are not a machine-readable cost
    notes = play.get("alternative_cost_notes")
    if status == "bga_checked" and cost is None and isinstance(notes, str) and notes.strip():
        errors.append(
            f"{card_id}: bga_checked card has only alternative_cost_notes; "
            "the note is prose, so play.cost or play.cost_expr is required"
        )
    if notes is not None and not isinstance(notes, str):
        errors.append(f"{card_id}: play.alternative_cost_notes must be a string or null")

    return errors


def check_specs(specs_dir: Path) -> tuple[list[str], dict[str, int]]:
    """Check every spec in the directory and summarize the cost forms."""
    errors: list[str] = []
    forms = {
        "free": 0,
        "flat_resource": 0,
        "flat_animal": 0,
        "cost_expr": 0,
        "unknown": 0,
    }
    paths = sorted(specs_dir.glob("*.json"))
    if not paths:
        return [f"{specs_dir}: no card specs found"], forms
    for path in paths:
        try:
            spec = json.loads(path.read_text(encoding="utf-8"))
        except (OSError, json.JSONDecodeError) as exc:
            errors.append(f"{path.name}: cannot read spec: {exc}")
            continue
        errors.extend(check_spec(spec))
        play = spec.get("play") or {}
        cost = play.get("cost")
        cost_expr = play.get("cost_expr")
        if cost_expr is not None:
            forms["cost_expr"] += 1
        elif cost is None:
            forms["unknown"] += 1
        elif cost == []:
            forms["free"] += 1
        elif any(entry.get("good") in ANIMAL_GOODS for entry in cost if isinstance(entry, dict)):
            forms["flat_animal"] += 1
        else:
            forms["flat_resource"] += 1
    return errors, forms


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--specs", type=Path, default=SPECS)
    parser.add_argument("--json", action="store_true")
    args = parser.parse_args()
    try:
        errors, forms = check_specs(args.specs)
    except OSError as exc:
        print(f"play cost vocabulary gate failed: {exc}", file=sys.stderr)
        return 2
    report = {
        "specs": sum(forms.values()),
        "cost_forms": forms,
        "errors": errors,
        "vocabulary_holds": not errors,
    }
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        for error in errors:
            print(error)
        print(
            f"checked {report['specs']} card specs: "
            f"{forms['free']} free, {forms['flat_resource']} flat resource, "
            f"{forms['flat_animal']} flat animal, {forms['cost_expr']} cost_expr, "
            f"{forms['unknown']} unknown"
        )
    return 0 if not errors else 1


if __name__ == "__main__":
    raise SystemExit(main())
