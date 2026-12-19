"""Tests for the CardEffect metadata table gate (C1, Issue #2117)."""
import json
import tempfile
import unittest
from pathlib import Path

from scripts.audit_card_effect_meta import (
    build_report,
    card_effect_variants,
    main,
    snake_case,
    table_rows,
)

ROOT = Path(__file__).resolve().parents[1]

ENUM = """\
pub enum CardEffect {
    /// Doc comment.
    OnPlayGain { good: Good, amount: u32 },
    Prerequisite { rule: CardRequirement },
    EndScoringBonus,
    #[cfg(test)]
    PendingProbe { .. },
}
"""

TABLE = """\
use crate::cards::CardEffect;

#[derive(Clone, Copy)]
pub enum TriggerPhase {
    Replace,
    Before,
    Interrupt,
    After,
}

pub fn meta(effect: &CardEffect) -> EffectMeta {
    match effect {
        #[cfg(test)]
        CardEffect::PendingProbe { .. } => EffectMeta::new(TriggerPhase::Interrupt, "pending_probe"),
        CardEffect::OnPlayGain { .. } => EffectMeta::new(TriggerPhase::Before, "on_play_gain"),
        CardEffect::Prerequisite { .. } => EffectMeta::new(TriggerPhase::Replace, "prerequisite"),
        CardEffect::EndScoringBonus => EffectMeta::new(TriggerPhase::After, "end_scoring_bonus"),
    }
}
"""


def write_tree(root: Path, enum_src: str = ENUM, table_src: str = TABLE) -> None:
    (root / "src" / "cards").mkdir(parents=True, exist_ok=True)
    (root / "data").mkdir(parents=True, exist_ok=True)
    (root / "src" / "cards" / "mod.rs").write_text(enum_src, encoding="utf-8")
    (root / "src" / "card_effect_meta.rs").write_text(table_src, encoding="utf-8")


class FixtureTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        write_tree(self.root)

    def tearDown(self):
        self.tmp.cleanup()

    def test_a_complete_table_has_no_problems(self):
        self.assertEqual(main(["--root", str(self.root), "--update"]), 0)
        report = build_report(self.root)
        self.assertEqual(report["problems"], [])
        self.assertEqual(report["variants"], 4)
        self.assertEqual(report["rows"], 4)

    def test_a_missing_row_is_reported(self):
        write_tree(
            self.root,
            table_src=TABLE.replace(
                '        CardEffect::EndScoringBonus => EffectMeta::new(TriggerPhase::After, "end_scoring_bonus"),\n',
                "",
            ),
        )
        report = build_report(self.root)
        self.assertTrue(any("EndScoringBonus" in p for p in report["problems"]))

    def test_a_row_for_an_unknown_variant_is_reported(self):
        write_tree(
            self.root,
            table_src=TABLE.replace(
                "    }\n}\n",
                '        CardEffect::Removed => EffectMeta::new(TriggerPhase::After, "removed"),\n    }\n}\n',
            ),
        )
        report = build_report(self.root)
        self.assertTrue(any("Removed" in p for p in report["problems"]))

    def test_a_non_snake_case_tag_is_reported(self):
        write_tree(
            self.root,
            table_src=TABLE.replace('"on_play_gain"', '"OnPlayGain"'),
        )
        report = build_report(self.root)
        self.assertTrue(any("on_play_gain" in p for p in report["problems"]))

    def test_an_unknown_phase_is_reported(self):
        write_tree(
            self.root,
            table_src=TABLE.replace(
                'EffectMeta::new(TriggerPhase::Replace, "prerequisite")',
                'EffectMeta::new(TriggerPhase::Core, "prerequisite")',
            ),
        )
        report = build_report(self.root)
        self.assertTrue(any("core" in p for p in report["problems"]))

    def test_a_duplicate_arm_is_an_error(self):
        write_tree(
            self.root,
            table_src=TABLE.replace(
                "    }\n}\n",
                '        CardEffect::EndScoringBonus => EffectMeta::new(TriggerPhase::After, "again"),\n    }\n}\n',
            ),
        )
        with self.assertRaises(ValueError):
            table_rows(self.root)

    def test_the_frozen_json_must_match_the_table(self):
        self.assertEqual(main(["--root", str(self.root), "--update"]), 0)
        frozen = self.root / "data" / "card-effect-meta.json"
        data = json.loads(frozen.read_text(encoding="utf-8"))
        data["card_effects"][0]["phase"] = "before"
        frozen.write_text(json.dumps(data, indent=2) + "\n", encoding="utf-8")
        report = build_report(self.root)
        self.assertTrue(any("does not match" in p for p in report["problems"]))
        self.assertEqual(main(["--root", str(self.root), "--update"]), 0)
        self.assertEqual(build_report(self.root)["problems"], [])

    def test_a_missing_frozen_json_is_reported(self):
        report = build_report(self.root)
        self.assertTrue(any("missing" in p for p in report["problems"]))

    def test_snake_case(self):
        self.assertEqual(snake_case("OnPlayGain"), "on_play_gain")
        self.assertEqual(snake_case("EndScoringBonus"), "end_scoring_bonus")


class RealTreeTests(unittest.TestCase):
    def test_the_real_table_covers_every_variant(self):
        report = build_report(ROOT)
        self.assertEqual(report["problems"], [])
        self.assertEqual(report["variants"], report["rows"])

    def test_payload_dependent_variants_are_explicit(self):
        rows = table_rows(ROOT)
        self.assertEqual(rows["Passive"]["phase"], "payload")
        self.assertEqual(rows["PlowField"]["phase"], "payload")
        self.assertEqual(rows["Passive"]["tag"], "passive")

    def test_the_enum_has_one_row_per_variant(self):
        variants = card_effect_variants(ROOT)
        rows = table_rows(ROOT)
        self.assertEqual(sorted(variants), sorted(rows))
        self.assertGreater(len(variants), 250)

    def test_the_known_tag_exception_is_the_only_one(self):
        rows = table_rows(ROOT)
        self.assertEqual(
            rows["HarvestFieldGainPointsIfFarmyardFull"]["tag"],
            "harvest_field_points_if_farmyard_full",
        )


if __name__ == "__main__":
    unittest.main()
