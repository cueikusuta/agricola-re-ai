"""scripts/sync_card_ledger.py の判定規則の単体テスト。"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.sync_card_ledger import derive_status, is_unwired, parse_unwired_rule  # noqa: E402

REGISTRY_SNIPPET = """
    fn has_unwired_gameplay_effect(&self) -> bool {
        use crate::cards::CardEffect::*;
        if self.external_id == "D027" {
            return true;
        }
        if self.external_id == "A037" && self.effects.is_empty() {
            return true;
        }
        self.effects.iter().any(|effect| {
            matches!(
                effect,
                OtherPlayerInterruptCard { .. }
                    | OnPlayCarriageTrip
                    | Passive { rule: crate::cards::PassiveRule::HardworkingManPersonalSpace }
                    | StartRoundPlowFieldIfHouse { .. }
            )
        })
    }
"""


def definition(**overrides):
    base = {
        "card_id": "A001",
        "in_default_registry": True,
        "variants": ["OnPlayGain"],
        "effects_state": "resolved",
        "effects_text": "vec![OnPlayGain { .. }]",
    }
    base.update(overrides)
    return base


class ParseUnwiredRuleTest(unittest.TestCase):
    def test_parses_ids_variants_and_passive_rules(self):
        always_ids, variants, passive_rules = parse_unwired_rule(REGISTRY_SNIPPET)
        self.assertEqual(always_ids, {"A037", "D027"})
        self.assertIn("OtherPlayerInterruptCard", variants)
        self.assertIn("OnPlayCarriageTrip", variants)
        self.assertIn("StartRoundPlowFieldIfHouse", variants)
        self.assertEqual(passive_rules, {"HardworkingManPersonalSpace"})

    def test_missing_function_raises(self):
        with self.assertRaises(ValueError):
            parse_unwired_rule("fn other() {}")


class IsUnwiredTest(unittest.TestCase):
    def setUp(self):
        rule = parse_unwired_rule(REGISTRY_SNIPPET)
        self.rule = (rule[0], rule[1] - {"Passive"}, rule[2])

    def test_always_id_is_unwired(self):
        self.assertTrue(is_unwired("D027", [definition()], self.rule))

    def test_unwired_variant(self):
        d = definition(variants=["OtherPlayerInterruptCard"])
        self.assertTrue(is_unwired("A128", [d], self.rule))

    def test_passive_with_other_rule_is_wired(self):
        d = definition(variants=["Passive"], effects_text="Passive { rule: PassiveRule::Other }")
        self.assertFalse(is_unwired("A001", [d], self.rule))

    def test_passive_with_unwired_rule(self):
        d = definition(
            variants=["Passive"],
            effects_text="Passive { rule: PassiveRule::HardworkingManPersonalSpace }",
        )
        self.assertTrue(is_unwired("D127", [d], self.rule))


class DeriveStatusTest(unittest.TestCase):
    def setUp(self):
        rule = parse_unwired_rule(REGISTRY_SNIPPET)
        self.rule = (rule[0], rule[1] - {"Passive"}, rule[2])

    def test_no_definition_is_not_started(self):
        self.assertEqual(derive_status("A001", [], self.rule, set(), "implemented"), "not_started")

    def test_unregistered_is_in_progress(self):
        d = definition(in_default_registry=False)
        self.assertEqual(derive_status("A001", [d], self.rule, {"A001"}, "not_started"), "in_progress")

    def test_unwired_is_in_progress_even_when_tested(self):
        d = definition(variants=["OtherPlayerInterruptCard"])
        self.assertEqual(derive_status("A142", [d], self.rule, {"A142"}, "tested"), "in_progress")

    def test_dispatchable_with_evidence_is_tested(self):
        self.assertEqual(derive_status("A001", [definition()], self.rule, {"A001"}, "not_started"), "tested")

    def test_dispatchable_without_evidence_is_implemented(self):
        self.assertEqual(derive_status("A001", [definition()], self.rule, set(), "not_started"), "implemented")

    def test_tested_without_evidence_is_kept(self):
        self.assertEqual(derive_status("A030", [definition()], self.rule, set(), "tested"), "tested")


if __name__ == "__main__":
    unittest.main()
