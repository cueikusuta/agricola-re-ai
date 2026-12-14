"""Regression tests for the V08 play-cost vocabulary gate.

The gate in ``scripts/validate_play_cost_vocabulary.py`` is the
machine-checkable half of the V08 chapter of
``docs/bga-card-effect-vocabulary.md``. These tests pin the rules that the
chapter states, using real card specs plus temporary mutations:

* the flat ``play.cost`` array is an AND list of resource costs;
* ``play.cost`` and ``play.cost_expr`` are mutually exclusive;
* ``play.cost_expr`` follows the V08 JSON grammar (item / all_of / one_of /
  by_round) and its item kinds, quantity sources and improvement tokens;
* ``one_of`` needs at least two branches and ``by_round`` bands must not
  overlap;
* a ``bga_checked`` card has its play cost decided, and prose in
  ``alternative_cost_notes`` never counts as a decided cost.
"""
from __future__ import annotations

import json
import subprocess
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "scripts"))

from validate_play_cost_vocabulary import check_spec  # noqa: E402

SCRIPT = ROOT / "scripts" / "validate_play_cost_vocabulary.py"
SPECS_DIR = ROOT / "data" / "bga-card-specs"


def load_spec(card_id: str) -> dict:
    return json.loads((SPECS_DIR / f"{card_id}.json").read_text(encoding="utf-8"))


def make_spec(card_id: str, **play_overrides) -> dict:
    """Build a minimal spec with the given `play` overrides."""
    spec = {
        "schema_version": 1,
        "card_id": card_id,
        "identity": {"kind": "minor_improvement", "name_ja": "テスト", "name_en": "Test"},
        "bga": {
            "listed": "yes",
            "playable": "yes",
            "ban_status": "none",
            "base_2016": "no",
            "eligibility": {"2": "yes", "3": "yes", "4": "yes"},
            "references": [],
        },
        "play": {
            "action": "minor_improvement",
            "cost": [{"good": "wood", "amount": 1}],
            "prerequisites": [],
            "printed_points": 0,
        },
        "effects": [],
        "post_play": {"destination": "played_area"},
        "review": {
            "status": "bga_checked",
            "unresolved_fields": [],
            "test_case_ids": [],
            "checked_by": "test",
            "checked_on": "2026-12-05",
            "implementation_status": "not_started",
            "notes": "",
        },
    }
    spec["play"].update(play_overrides)
    return spec


def good_item(good: str, amount: int) -> dict:
    return {"type": "item", "item": {"kind": "good", "good": good, "amount": amount}}


class FlatCostRules(unittest.TestCase):
    """The flat `play.cost` array is an AND list of resource costs."""

    def test_real_specs_pass(self) -> None:
        for path in sorted(SPECS_DIR.glob("*.json")):
            spec = json.loads(path.read_text(encoding="utf-8"))
            with self.subTest(card=spec.get("card_id")):
                self.assertEqual(check_spec(spec), [])

    def test_flat_cost_entry_shape_is_enforced(self) -> None:
        spec = make_spec("X001", cost=[{"good": "wood", "amount": 1, "note": "extra"}])
        errors = check_spec(spec)
        self.assertTrue(any("unexpected keys" in error for error in errors), errors)

    def test_flat_cost_amount_must_be_positive(self) -> None:
        spec = make_spec("X002", cost=[{"good": "wood", "amount": 0}])
        errors = check_spec(spec)
        self.assertTrue(any("must be a positive integer" in error for error in errors), errors)

    def test_flat_cost_rejects_repeated_good(self) -> None:
        spec = make_spec(
            "X003",
            cost=[{"good": "wood", "amount": 1}, {"good": "wood", "amount": 2}],
        )
        errors = check_spec(spec)
        self.assertTrue(any("repeats" in error for error in errors), errors)

    def test_flat_cost_rejects_unknown_good_token(self) -> None:
        spec = make_spec("X004", cost=[{"good": "gold", "amount": 1}])
        errors = check_spec(spec)
        self.assertTrue(any("not a known cost token" in error for error in errors), errors)

    def test_empty_cost_is_confirmed_free(self) -> None:
        spec = make_spec("X005", cost=[])
        self.assertEqual(check_spec(spec), [])

    def test_unknown_cost_is_allowed_for_unresolved_cards(self) -> None:
        spec = make_spec("X006", cost=None)
        spec["review"]["status"] = "needs_resolution"
        self.assertEqual(check_spec(spec), [])


class MutualExclusionRules(unittest.TestCase):
    """`play.cost` may coexist with `cost_expr` only when subsumed by it.

    Mainline schema evolution (PR #815 round-3 merge): specs such as
    C060/E002/E047 carry the flat cost as the fixed projection of a
    structured cost_expr, so both fields are present legitimately.
    """

    def test_both_present_unsubsumed_is_rejected(self) -> None:
        spec = make_spec(
            "X010",
            cost=[{"good": "wood", "amount": 1}],
            cost_expr=good_item("food", 2),
        )
        errors = check_spec(spec)
        self.assertTrue(any("not subsumed" in error for error in errors), errors)

    def test_both_present_subsumed_is_allowed(self) -> None:
        spec = make_spec(
            "X012",
            cost=[{"good": "wood", "amount": 1}],
            cost_expr={
                "type": "all_of",
                "items": [good_item("wood", 1), good_item("food", 2)],
            },
        )
        self.assertEqual(check_spec(spec), [])

    def test_cost_expr_alone_is_allowed(self) -> None:
        spec = make_spec("X011", cost=None, cost_expr=good_item("food", 2))
        self.assertEqual(check_spec(spec), [])


class CostExprGrammarRules(unittest.TestCase):
    """`cost_expr` follows the V08 JSON grammar."""

    def test_unknown_node_type_is_rejected(self) -> None:
        spec = make_spec("X020", cost=None, cost_expr={"type": "dynamic", "value": 1})
        errors = check_spec(spec)
        self.assertTrue(any("is not a V08 cost expression type" in error for error in errors), errors)

    def test_unknown_item_kind_is_rejected(self) -> None:
        spec = make_spec(
            "X021",
            cost=None,
            cost_expr={"type": "item", "item": {"kind": "gold", "amount": 1}},
        )
        errors = check_spec(spec)
        self.assertTrue(any("is not a V08 cost item kind" in error for error in errors), errors)

    def test_good_item_rejects_non_resource_good(self) -> None:
        spec = make_spec(
            "X022",
            cost=None,
            cost_expr={"type": "item", "item": {"kind": "good", "good": "gold", "amount": 1}},
        )
        errors = check_spec(spec)
        self.assertTrue(any("is not a stock resource" in error for error in errors), errors)

    def test_dynamic_quantity_source_is_allowed(self) -> None:
        spec = make_spec(
            "X023",
            cost=None,
            cost_expr={
                "type": "item",
                "item": {
                    "kind": "good",
                    "good": "clay",
                    "amount": {"source": "family_count"},
                },
            },
        )
        self.assertEqual(check_spec(spec), [])

    def test_unknown_quantity_source_is_rejected(self) -> None:
        spec = make_spec(
            "X024",
            cost=None,
            cost_expr={
                "type": "item",
                "item": {"kind": "good", "good": "clay", "amount": {"source": "moon_phase"}},
            },
        )
        errors = check_spec(spec)
        self.assertTrue(any("is not a known source" in error for error in errors), errors)

    def test_non_resource_items_are_allowed(self) -> None:
        for item in (
            {"kind": "animal", "animal": "sheep", "amount": 1},
            {"kind": "return_stable", "amount": 1},
            {"kind": "spend_fence", "amount": 1},
            {"kind": "return_or_cook_animal", "animal": "cattle", "amount": 1},
            {"kind": "return_improvement", "options": ["fireplace2", "hearth4"]},
        ):
            with self.subTest(kind=item["kind"]):
                spec = make_spec("X025", cost=None, cost_expr={"type": "item", "item": item})
                self.assertEqual(check_spec(spec), [])

    def test_unknown_improvement_option_is_rejected(self) -> None:
        spec = make_spec(
            "X026",
            cost=None,
            cost_expr={
                "type": "item",
                "item": {"kind": "return_improvement", "options": ["fireplace_2"]},
            },
        )
        errors = check_spec(spec)
        self.assertTrue(any("is not a known improvement" in error for error in errors), errors)

    def test_return_improvement_needs_at_least_one_option(self) -> None:
        spec = make_spec(
            "X027",
            cost=None,
            cost_expr={"type": "item", "item": {"kind": "return_improvement", "options": []}},
        )
        errors = check_spec(spec)
        self.assertTrue(any("non-empty array" in error for error in errors), errors)

    def test_or_cost_needs_two_branches(self) -> None:
        spec = make_spec(
            "X028",
            cost=None,
            cost_expr={"type": "one_of", "options": [good_item("food", 2)]},
        )
        errors = check_spec(spec)
        self.assertTrue(any("at least 2 branches" in error for error in errors), errors)

    def test_or_cost_with_two_branches_is_allowed(self) -> None:
        spec = make_spec(
            "X029",
            cost=None,
            cost_expr={
                "type": "one_of",
                "options": [good_item("food", 2), good_item("grain", 1)],
            },
        )
        self.assertEqual(check_spec(spec), [])

    def test_nested_or_inside_and_is_allowed(self) -> None:
        spec = make_spec(
            "X030",
            cost=None,
            cost_expr={
                "type": "all_of",
                "items": [
                    {
                        "type": "one_of",
                        "options": [good_item("wood", 1), good_item("clay", 1)],
                    },
                    good_item("reed", 1),
                ],
            },
        )
        self.assertEqual(check_spec(spec), [])

    def test_by_round_bands_must_not_overlap(self) -> None:
        spec = make_spec(
            "X031",
            cost=None,
            cost_expr={
                "type": "by_round",
                "bands": [
                    {"min_round": 1, "max_round": 3, "cost": good_item("grain", 1)},
                    {"min_round": 3, "max_round": 5, "cost": good_item("food", 1)},
                ],
            },
        )
        errors = check_spec(spec)
        self.assertTrue(any("overlap" in error for error in errors), errors)

    def test_by_round_bands_may_be_adjacent(self) -> None:
        spec = make_spec(
            "X032",
            cost=None,
            cost_expr={
                "type": "by_round",
                "bands": [
                    {"min_round": 1, "max_round": 3, "cost": good_item("grain", 1)},
                    {"min_round": 4, "max_round": 5, "cost": good_item("food", 1)},
                ],
            },
        )
        self.assertEqual(check_spec(spec), [])

    def test_by_round_band_bounds_are_checked(self) -> None:
        spec = make_spec(
            "X033",
            cost=None,
            cost_expr={
                "type": "by_round",
                "bands": [{"min_round": 5, "max_round": 3, "cost": good_item("grain", 1)}],
            },
        )
        errors = check_spec(spec)
        self.assertTrue(any("exceeds max_round" in error for error in errors), errors)

    def test_by_round_band_above_round_14_is_rejected(self) -> None:
        spec = make_spec(
            "X034",
            cost=None,
            cost_expr={
                "type": "by_round",
                "bands": [{"min_round": 1, "max_round": 15, "cost": good_item("grain", 1)}],
            },
        )
        errors = check_spec(spec)
        self.assertTrue(any("must be <= 14" in error for error in errors), errors)

    def test_extra_keys_in_a_node_are_rejected(self) -> None:
        spec = make_spec(
            "X035",
            cost=None,
            cost_expr={"type": "item", "item": good_item("food", 2)["item"], "extra": 1},
        )
        errors = check_spec(spec)
        self.assertTrue(any("unexpected keys" in error for error in errors), errors)


class ResolutionRules(unittest.TestCase):
    """A `bga_checked` card has a decided, machine-readable play cost."""

    def test_bga_checked_without_any_cost_is_rejected(self) -> None:
        spec = make_spec("X040", cost=None)
        errors = check_spec(spec)
        self.assertTrue(any("neither play.cost nor play.cost_expr" in error for error in errors), errors)

    def test_bga_checked_with_only_prose_notes_is_rejected(self) -> None:
        spec = make_spec(
            "X041",
            cost=None,
            alternative_cost_notes="return one かまど or 調理場 to the supply instead of a resource cost",
        )
        errors = check_spec(spec)
        self.assertTrue(any("only alternative_cost_notes" in error for error in errors), errors)

    def test_needs_resolution_with_only_prose_notes_is_allowed(self) -> None:
        spec = make_spec(
            "X042",
            cost=None,
            alternative_cost_notes="return one かまど or 調理場 to the supply instead of a resource cost",
        )
        spec["review"]["status"] = "needs_resolution"
        self.assertEqual(check_spec(spec), [])

    def test_notes_must_be_a_string_or_null(self) -> None:
        spec = make_spec("X043", cost=None, alternative_cost_notes=17)
        spec["review"]["status"] = "needs_resolution"
        errors = check_spec(spec)
        self.assertTrue(any("must be a string or null" in error for error in errors), errors)


class ScriptIntegration(unittest.TestCase):
    """The gate script itself runs clean over the committed specs."""

    def test_script_exits_zero_on_the_repository_specs(self) -> None:
        result = subprocess.run(
            [sys.executable, str(SCRIPT), "--json"],
            capture_output=True,
            text=True,
            cwd=ROOT,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        report = json.loads(result.stdout)
        self.assertEqual(report["errors"], [])
        self.assertTrue(report["vocabulary_holds"])
        self.assertEqual(report["specs"], len(list(SPECS_DIR.glob("*.json"))))

    def test_script_fails_on_a_mutated_spec_directory(self) -> None:
        import tempfile

        with tempfile.TemporaryDirectory() as tmp:
            tmp_dir = Path(tmp)
            broken = load_spec("A064")
            broken["play"]["cost_expr"] = {"type": "one_of", "options": [good_item("food", 2)]}
            broken["play"]["cost"] = None
            (tmp_dir / "A064.json").write_text(
                json.dumps(broken, ensure_ascii=False, indent=2), encoding="utf-8"
            )
            result = subprocess.run(
                [sys.executable, str(SCRIPT), "--specs", str(tmp_dir)],
                capture_output=True,
                text=True,
                cwd=ROOT,
            )
            self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
            self.assertIn("at least 2 branches", result.stdout)


class RelatedCardCases(unittest.TestCase):
    """The two cards this chapter names keep their current, honest state.

    A060 東洋かまど returns a かまど/調理場 instead of paying resources and
    A097 新入生 is a zero-cost occupation. Neither may be silently promoted
    to a decided cost by this chapter: A060 still needs its exchange timing
    and A097 its identity/limit semantics, so both stay fail-closed.
    """

    def test_a060_is_still_unresolved_with_its_prose_note(self) -> None:
        spec = load_spec("A060")
        self.assertEqual(spec["review"]["status"], "needs_resolution")
        self.assertIsNone(spec["play"]["cost"])
        self.assertIsNone(spec["play"].get("cost_expr"))
        self.assertIn("かまど", spec["play"]["alternative_cost_notes"])
        self.assertEqual(check_spec(spec), [])

    def test_a097_is_a_confirmed_free_occupation(self) -> None:
        spec = load_spec("A097")
        self.assertEqual(spec["play"]["cost"], [])
        self.assertEqual(spec["play"]["action"], "occupation")
        self.assertEqual(check_spec(spec), [])


if __name__ == "__main__":
    unittest.main()
