"""Guard the player-count eligibility rule (Issue #202).

The BGA base ledger resolves ``eligible_2/3/4`` from the official card-number
rule for decks A-D and uses direct print evidence for individual E cards.
These tests fail when the ledger
drifts from the rule, when the basis columns are lost, or when the script stops
being idempotent.
"""
from __future__ import annotations

import csv
import importlib.util
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "data" / "bga-card-base-ledger.csv"
E098_PRINT = "https://agricola.cloudfree.jp/wp-content/uploads/E098.jpg"
RULEBOOK = "https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf"
RANGES = [
    (1, 84, "yes", "yes", "yes"),
    (85, 126, "yes", "yes", "yes"),
    (127, 147, "no", "yes", "yes"),
    (148, 168, "no", "no", "yes"),
]
RULE_DECKS = {"A", "B", "C", "D"}
E_RULE_CARDS = {"E148", "E159", "E166"}


def load_rows() -> list[dict]:
    with BASE.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle))


def expected(number: int):
    for first, last, two, three, four in RANGES:
        if first <= number <= last:
            return two, three, four
    return None


def load_script():
    spec = importlib.util.spec_from_file_location(
        "apply_card_eligibility", ROOT / "scripts" / "apply_card_eligibility.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class EligibilityTest(unittest.TestCase):
    def setUp(self) -> None:
        self.rows = load_rows()

    def test_ledger_matches_the_card_number_rule(self) -> None:
        self.assertEqual(len(self.rows), 840)
        for row in self.rows:
            card_id = row["card_id"]
            number = int(card_id[1:])
            if row["deck"] in RULE_DECKS or card_id in E_RULE_CARDS:
                two, three, four = expected(number)
                self.assertEqual(
                    (row["eligible_2"], row["eligible_3"], row["eligible_4"]),
                    (two, three, four),
                    f"{card_id}: eligibility drifted from the rule",
                )
                self.assertEqual(row["eligibility_basis"], "consul_dirigens_rule")
                self.assertEqual(row["eligibility_source_url"], RULEBOOK)
            elif row["eligibility_basis"] == "printed_card":
                self.assertTrue(row["eligibility_source_url"].startswith("https://"), card_id)
                self.assertTrue(
                    all(row[f"eligible_{n}"] in {"yes", "no"} for n in (2, 3, 4)),
                    card_id,
                )
            else:
                self.assertEqual(row["eligibility_basis"], "unknown", card_id)
                self.assertEqual(row["eligibility_source_url"], "", card_id)
                self.assertEqual(
                    (row["eligible_2"], row["eligible_3"], row["eligible_4"]),
                    ("unknown", "unknown", "unknown"),
                    f"{card_id}: a card without direct print evidence must stay unknown",
                )

    def test_card_number_matches_the_card_kind(self) -> None:
        for row in self.rows:
            number = int(row["card_id"][1:])
            kind = row["kind"]
            if number <= 84:
                self.assertIn(kind, ("minor_improvement", "multi_type"), row["card_id"])
            else:
                self.assertEqual(kind, "occupation", row["card_id"])

    def test_rulebook_url_is_recorded(self) -> None:
        bases = {row["eligibility_basis"] for row in self.rows}
        self.assertEqual(bases, {"consul_dirigens_rule", "printed_card", "unknown"})
        self.assertTrue(RULEBOOK.startswith("https://"))

    def test_script_reapply_is_idempotent(self) -> None:
        script = load_script()
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            ledger = root / BASE.name
            ledger.write_bytes(BASE.read_bytes())
            specs = root / "specs"
            specs.mkdir()
            source = ROOT / "data" / "bga-card-specs" / "E098.json"
            (specs / source.name).write_bytes(source.read_bytes())
            with patch.object(script, "BASE", ledger), patch.object(script, "SPECS", specs):
                self.assertEqual(script.main(["apply_card_eligibility.py"]), 0)
                first = ledger.read_bytes()
                self.assertEqual(script.main(["apply_card_eligibility.py"]), 0)
                self.assertEqual(ledger.read_bytes(), first)
            with ledger.open(encoding="utf-8-sig", newline="") as result:
                self.assertEqual(list(csv.DictReader(result)), self.rows)
            self.assertEqual((specs / source.name).read_bytes(), source.read_bytes())

    def test_print_evidence_preserves_the_a_d_gate(self) -> None:
        sys.path.insert(0, str(ROOT / "scripts"))
        try:
            import validate_bga_card_specs as validator
        finally:
            sys.path.pop(0)
        prodigy = next(row for row in self.rows if row["card_id"] == "E098")
        self.assertEqual(prodigy["eligibility_basis"], "printed_card")
        self.assertEqual(prodigy["eligibility_source_url"], E098_PRINT)
        self.assertEqual([prodigy[f"eligible_{n}"] for n in (2, 3, 4)], ["yes"] * 3)
        for card_id, fields, expected_error in (
            ("E098", {"eligibility_source_url": ""}, "printed eligibility requires"),
            ("E098", {"eligible_3": "unknown"}, "printed eligibility requires"),
            ("A098", {"eligibility_basis": "printed_card",
                      "eligibility_source_url": E098_PRINT}, "A-D row has no eligibility basis"),
        ):
            with self.subTest(card_id=card_id, fields=fields), tempfile.TemporaryDirectory() as directory:
                ledger = Path(directory) / BASE.name
                with ledger.open("w", encoding="utf-8-sig", newline="") as target:
                    writer = csv.DictWriter(target, fieldnames=list(self.rows[0]))
                    writer.writeheader()
                    writer.writerows(
                        dict(row, **fields) if row["card_id"] == card_id else row
                        for row in self.rows
                    )
                with patch.object(validator, "BASE", ledger):
                    _, errors = validator.load_base()
                self.assertTrue(any(card_id in e and expected_error in e for e in errors), errors)

    def test_spec_snapshots_follow_the_ledger(self) -> None:
        by_id = {row["card_id"]: row for row in self.rows}
        for path in sorted((ROOT / "data" / "bga-card-specs").glob("*.json")):
            item = json.loads(path.read_text(encoding="utf-8"))
            row = by_id[item["card_id"]]
            self.assertEqual(
                item["bga"]["eligibility"],
                {
                    "2": row["eligible_2"],
                    "3": row["eligible_3"],
                    "4": row["eligible_4"],
                },
                f"{item['card_id']}: spec eligibility differs from the base ledger",
            )


if __name__ == "__main__":
    unittest.main()
