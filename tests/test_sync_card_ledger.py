"""scripts/sync_card_ledger.py の判定規則の単体テスト。"""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.card_impl_diff import collect_per_card_sources, index_cards  # noqa: E402
from scripts.card_impl_diff import collect_sources  # noqa: E402
from scripts.sync_card_ledger import (  # noqa: E402
    REGISTRY_RS,
    derive_status,
    is_unwired,
    owning_test_evidence,
    parse_unwired_rule,
)

REGISTRY_SNIPPET = """
    fn has_unwired_gameplay_effect(&self) -> bool {
        use crate::cards::CardEffect::*;
        if self.kind == crate::cards::CardKind::MultiType {
            return true;
        }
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

    fn unrelated(&self) -> bool {
        self.external_id == "B999"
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
    def test_parses_ids_variants_passive_rules_and_kinds(self):
        always_ids, variants, passive_rules, unwired_kinds = parse_unwired_rule(
            REGISTRY_SNIPPET
        )
        # 後続関数の B999 を拾わないこと（関数本体だけを切り出す）。
        self.assertEqual(always_ids, {"A037", "D027"})
        self.assertIn("OtherPlayerInterruptCard", variants)
        self.assertIn("OnPlayCarriageTrip", variants)
        self.assertIn("StartRoundPlowFieldIfHouse", variants)
        self.assertEqual(passive_rules, {"HardworkingManPersonalSpace"})
        self.assertEqual(unwired_kinds, {"multi_type"})

    def test_missing_function_raises(self):
        with self.assertRaises(ValueError):
            parse_unwired_rule("fn other() {}")


class IsUnwiredTest(unittest.TestCase):
    def setUp(self):
        rule = parse_unwired_rule(REGISTRY_SNIPPET)
        self.rule = (rule[0], rule[1] - {"Passive"}, rule[2], rule[3])

    def test_always_id_is_unwired(self):
        self.assertTrue(is_unwired("D027", [definition()], self.rule))

    def test_unwired_variant(self):
        d = definition(variants=["OtherPlayerInterruptCard"])
        self.assertTrue(is_unwired("A128", [d], self.rule))

    def test_unwired_kind_is_unwired(self):
        d = definition(kind="multi_type")
        self.assertTrue(is_unwired("D025", [d], self.rule))

    def test_wired_kind_is_not_unwired_by_kind(self):
        d = definition(kind="occupation")
        self.assertFalse(is_unwired("A001", [d], self.rule))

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
        self.rule = (rule[0], rule[1] - {"Passive"}, rule[2], rule[3])

    def test_no_definition_is_not_started(self):
        self.assertEqual(derive_status("A001", [], self.rule, set()), "not_started")

    def test_unregistered_is_in_progress(self):
        d = definition(in_default_registry=False)
        self.assertEqual(derive_status("A001", [d], self.rule, {"A001"}), "in_progress")

    def test_band_d_disjunction_preserves_tested_d056(self):
        sources = collect_per_card_sources(ROOT / "src/cards/per_card")
        sources["src/cards/band_d.rs"] = """\
pub fn verified_band_d_cards() -> Vec<CardDefinition> {
    vec![].into_iter().chain(crate::cards::all_per_card_definitions()
        .into_iter().filter(|card| card.id == "D056" || card.id == "D114"),
    ).collect()
}
"""
        definitions, _ = index_cards(sources)
        rows = [row for row in definitions if row["card_id"] == "D056"]
        self.assertEqual(derive_status("D056", rows, self.rule, {"D056"}), "tested")

    def test_real_tree_preserves_d056_and_recognizes_d114_in_band_d(self):
        definitions, _ = index_cards(collect_sources())
        rule = parse_unwired_rule(REGISTRY_RS.read_text(encoding="utf-8"))
        rule = (rule[0], rule[1] - {"Passive"}, rule[2], rule[3])
        evidence = owning_test_evidence()
        by_card = {}
        for row in definitions:
            by_card.setdefault(row["card_id"], []).append(row)
        self.assertEqual(by_card["D056"][0]["registered_pools"], ["verified_band_d_cards"])
        self.assertEqual(derive_status("D056", by_card["D056"], rule, evidence), "tested")
        self.assertEqual(by_card["D114"][0]["registered_pools"], ["verified_band_d_cards"])
        self.assertEqual(derive_status("D114", by_card["D114"], rule, evidence), "tested")

    def test_unwired_is_in_progress_even_with_owning_test(self):
        d = definition(variants=["OtherPlayerInterruptCard"])
        self.assertEqual(derive_status("A142", [d], self.rule, {"A142"}), "in_progress")

    def test_dispatchable_with_owning_test_is_tested(self):
        self.assertEqual(derive_status("A001", [definition()], self.rule, {"A001"}), "tested")

    def test_dispatchable_without_owning_test_is_implemented(self):
        self.assertEqual(derive_status("A001", [definition()], self.rule, set()), "implemented")


if __name__ == "__main__":
    unittest.main()
