"""Contracts for the card-attached-zone vocabulary (V07/V13/V14 follow-up).

PR #682 promoted eight cards to `bga_checked` and encoded card storage / card
fields / card action spaces.  That branch also depended on a Rust foundation
(`CardStorage`, `VirtualField`, `Space::Card`) that `main` never merged, and it
marked the cards `implemented` in both the spec JSON and the base ledger.  This
data-only replacement keeps the reviewed effect wording and fixes the encodings
the same PR left ambiguous (D075 counted itself as 2 fields; E161 used a
provisional kind name).  At that time `src/` was unchanged, so every card stayed
`not_started`; engine implementations have since landed for some of them
(B055, E110), so the status assertions below follow the mechanical derivation
in `scripts/sync_card_ledger.py`: a card may claim implementation only when a
production definition exists, and the ledger and spec must agree.

These tests are source-to-spec consistency checks, NOT card-engine E2E tests.
"""
from __future__ import annotations

import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPECS = ROOT / "data" / "bga-card-specs"
TESTS = ROOT / "data" / "bga-card-tests"
LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
VOCABULARY = ROOT / "docs" / "bga-card-effect-vocabulary.md"

RESOLVED = ("B055", "C070", "D075", "E070", "E072", "E080", "E110", "E161")
HELD_OPEN = ("D116",)
ALL = RESOLVED + HELD_OPEN


def spec(card: str) -> dict:
    return json.loads((SPECS / f"{card}.json").read_text(encoding="utf-8"))


def contract(card: str) -> dict:
    return json.loads((TESTS / f"{card}.json").read_text(encoding="utf-8"))


def kinds(card: str) -> dict[str, dict]:
    """Map every `operation: other` kind used by a card to its first params."""
    found: dict[str, dict] = {}
    for effect in spec(card)["effects"]:
        for step in effect["steps"]:
            if step["operation"] == "other":
                found.setdefault(step["params"]["kind"], step["params"])
    return found


class CardZoneVocabularyContract(unittest.TestCase):
    def test_resolved_cards_are_bga_checked_and_held_open_card_is_not(self) -> None:
        for card in RESOLVED:
            item = spec(card)
            self.assertEqual(item["review"]["status"], "bga_checked", card)
            self.assertEqual(item["review"]["unresolved_fields"], [], card)
            self.assertTrue(item["effects"], f"{card}: resolved card needs effects")
        held = spec("D116")
        self.assertEqual(held["review"]["status"], "needs_resolution")
        self.assertTrue(held["review"]["unresolved_fields"],
                        "D116: the accumulation identity must stay an open question")

    def test_nothing_claims_rust_implementation_without_src_definition(self) -> None:
        import sys

        sys.path.insert(0, str(ROOT / "scripts"))
        from check_bga_card_status_consistency import SourceIndex

        defined = SourceIndex().defined
        for card in ALL:
            item = spec(card)
            if card not in defined:
                self.assertEqual(
                    item["review"]["implementation_status"], "not_started",
                    f"{card}: no production definition, must not claim engine implementation",
                )
            self.assertNotIn("v07_card_storage", item["review"]["notes"], card)

    def test_base_ledger_agrees_with_spec_and_src(self) -> None:
        import csv
        import sys

        sys.path.insert(0, str(ROOT / "scripts"))
        from check_bga_card_status_consistency import SourceIndex

        defined = SourceIndex().defined
        with LEDGER.open(encoding="utf-8-sig", newline="") as handle:
            rows = {row["card_id"]: row for row in csv.DictReader(handle)}
        for card in ALL:
            row = rows[card]
            self.assertEqual(
                row["implementation_status"],
                spec(card)["review"]["implementation_status"],
                card,
            )
            if card not in defined:
                self.assertEqual(row["implementation_status"], "not_started", card)
            self.assertEqual(row["engine_features"], "", card)
            self.assertEqual(
                row["review_status"], spec(card)["review"]["status"], card
            )

    def test_every_new_vocabulary_token_is_documented(self) -> None:
        text = VOCABULARY.read_text(encoding="utf-8")
        for card in ALL:
            for effect in spec(card)["effects"]:
                self.assertIn(f"`{effect['trigger']}`", text,
                              f"{card}: undocumented trigger {effect['trigger']}")
                for condition in effect["conditions"]:
                    self.assertIn(f"`{condition['predicate']}`", text,
                                  f"{card}: undocumented predicate")
                for step in effect["steps"]:
                    if step["operation"] == "other":
                        self.assertIn(f"`{step['params']['kind']}`", text,
                                      f"{card}: undocumented kind")

    def test_card_fields_split_scoring_count_from_planting_count(self) -> None:
        expected = {
            "C070": (1, 1, ["vegetable"], "vegetable"),
            "D075": (1, 2, ["wood"], "grain"),
            "E070": (1, 1, ["grain", "vegetable"], "normal"),
            "E072": (1, 1, ["any"], "normal"),
            "E080": (1, 3, ["stone"], "vegetable"),
        }
        for card, (counts, plants, crops, like) in expected.items():
            field = kinds(card)["card_as_field"]
            self.assertEqual(field["counts_as_fields"], counts, card)
            self.assertEqual(field["plants_as_fields"], plants, card)
            self.assertEqual(field["allowed_crops"], crops, card)
            self.assertEqual(field["sow_harvest_like"], like, card)
            self.assertFalse(field["is_farmyard_tile"], card)

    def test_d075_no_longer_counts_itself_as_two_fields(self) -> None:
        field = kinds("D075")["card_as_field"]
        self.assertEqual(field["counts_as_fields"], 1,
                         "D075 counts as 1 field; only the planting capacity is 2")
        self.assertEqual(field["plants_as_fields"], 2)
        for effect in spec("D075")["effects"]:
            for step in effect["steps"]:
                self.assertNotEqual(step["params"].get("kind"), "count_as_field",
                                    "the old amount=2 encoding is replaced")

    def test_e161_uses_the_unified_virtual_space_kind(self) -> None:
        space = kinds("E161")["grant_virtual_action_space"]
        self.assertEqual(space["space_id"], "elder_baker")
        self.assertEqual(space["access"], "owner_only")
        self.assertEqual(space["payload"]["params"],
                         {"good": "grain", "amount": 3})
        self.assertNotIn("grant_private_action_space", kinds("E161"),
                         "the provisional kind from docs/vocab-design is not used")
        major = kinds("E161")["allow_major_via_minor"]
        self.assertEqual(major["improvements"], ["stone_oven"])

    def test_b055_restock_is_a_top_up_not_a_plus_three(self) -> None:
        restock = kinds("B055")["restock_food_on_card"]
        self.assertEqual(restock["refill_to"], 3)
        self.assertEqual(restock["good"], "food")
        cases = {case["id"]: case for case in contract("B055")["cases"]}
        self.assertEqual(cases["B055-renovate-full"]["expected"]["food_on_card"], 3)
        self.assertEqual(cases["B055-empty-card"]["expected"]["owner_food_delta"], 0,
                         "taking from an empty card must not create negative food")

    def test_e110_wood_is_irretrievable_and_counts_per_wood(self) -> None:
        place = kinds("E110")["place_wood_on_card"]
        self.assertTrue(place["irretrievable"])
        self.assertEqual(place["source"], "owner_supply")
        feeding = next(e for e in spec("E110")["effects"]
                       if e["trigger"] == "harvest_feeding")
        amount = feeding["steps"][0]["params"]["amount"]
        self.assertEqual(amount, {"op": "count", "args": ["wood_on_card"]})
        cases = {case["id"]: case for case in contract("E110")["cases"]}
        self.assertEqual(cases["E110-wood-remains-on-card"]["expected"]["wood_on_card"], 2)

    def test_e070_trigger_is_removal_not_harvest(self) -> None:
        triggers = [effect["trigger"] for effect in spec("E070")["effects"]]
        self.assertIn("when_last_crop_removed_from_card", triggers)
        resow = kinds("E070")["resow_opposite_crop_on_card"]
        self.assertEqual(resow["resow"], "opposite_of_removed_good")
        self.assertEqual(sorted(resow["removed_goods"]), ["grain", "vegetable"])
        cases = {case["id"]: case for case in contract("E070")["cases"]}
        self.assertIn("E070-no-resow-partial", cases,
                      "a partial removal must not re-sow")

    def test_spec_test_case_ids_resolve_to_committed_cases(self) -> None:
        for card in ALL:
            ids = spec(card)["review"]["test_case_ids"]
            committed = [case["id"] for case in contract(card)["cases"]]
            self.assertEqual(len(committed), len(set(committed)), f"{card}: duplicate case")
            for case_id in ids:
                self.assertIn(case_id, committed, f"{card}: dangling test case reference")
            self.assertTrue(ids, f"{card}: no test contract")

    def test_case_ids_are_prefixed_with_the_card(self) -> None:
        for card in ALL:
            for case in contract(card)["cases"]:
                self.assertTrue(case["id"].startswith(card), case["id"])
                self.assertIn(case["scope"], (
                    "effect_only", "legal_play", "integration", "saved_replay", "privacy",
                ))


if __name__ == "__main__":
    unittest.main()
