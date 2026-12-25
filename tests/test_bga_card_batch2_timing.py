"""Focused review checks for Issue #226 A091–A114 (schema-level only)."""
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


def get(card: str, kind: str = "bga-card-specs") -> dict:
    path = ROOT / "data" / kind / f"{card}.json"
    return json.loads(path.read_text(encoding="utf-8"))


class Batch2TimingRegression(unittest.TestCase):
    def test_angler_before_collection(self) -> None:
        card = get("A095")
        self.assertEqual(card["effects"][0]["snapshot"], "before_event")
        cases = {c["id"]: c for c in get("A095", "bga-card-tests")["cases"]}
        denied = cases["A095-not-triggered"]
        self.assertEqual(denied["setup"]["space_food_before_use"], 3)
        self.assertEqual(denied["setup"]["space_food_after_use"], 0)
        self.assertEqual(denied["expected"]["major_or_minor_improvement_action_granted"], 0)

    def test_catcher_uses_pre_collection_pile(self) -> None:
        effects = get("A107")["effects"]
        self.assertEqual([e["snapshot"] for e in effects],
                         ["before_event", "before_event", "before_event"])
        cases = {c["id"]: c for c in get("A107", "bga-card-tests")["cases"]}
        self.assertEqual(cases["A107-second-worker-correct"]["expected"]["owner_food_delta"], 1)

    def test_wall_builder_consumes_all_own_markers(self) -> None:
        step = get("A111")["effects"][1]["steps"][0]
        self.assertEqual(step["params"]["kind"], "take_all_goods_from_round_space")
        self.assertTrue(step["params"]["consume_markers"])
        self.assertEqual(step["params"]["amount"], "all")
        cases = {c["id"]: c for c in get("A111", "bga-card-tests")["cases"]}
        overlapping = cases["A111-overlapping-events"]
        self.assertEqual(overlapping["expected"]["owner_food_delta"], 2)
        self.assertEqual(overlapping["expected"]["food_round_markers_by_card_after"]["A111"], 0)

    def test_a092_separate_grant_contract_is_checked(self) -> None:
        spec = get("A092")
        self.assertEqual(spec["review"]["status"], "bga_checked")
        self.assertEqual(spec["review"]["unresolved_fields"], [])
        params = spec["effects"][0]["steps"][0]["params"]
        self.assertTrue(params["ordinary_work_quota_unchanged"])
        self.assertEqual(params["adoption_ledger"], "separate_grant_and_adopted_placement")
        self.assertEqual(params["turn_timing"], "AB AB A? BBB")
        self.assertTrue(params["decline_out_for_round"])
        references = {reference["url"]: reference for reference in spec["bga"]["references"]}
        self.assertIn("https://en.boardgamearena.com/bug?id=47375", references)
        self.assertIn("duplicate of #47375", references[
            "https://en.boardgamearena.com/bug?id=48234"
        ]["note"])
        cases = {case["id"]: case for case in get("A092", "bga-card-tests")["cases"]}
        timing = cases["A092-timing-contract"]
        self.assertEqual(timing["expected"]["turn_timing"], "AB AB A? BBB")
        self.assertTrue(timing["expected"]["decline_out_for_round"])
        self.assertTrue(timing["expected"]["save_load_replay_equal"])

    def test_portmonger_a103_resolved_to_bga_checked(self) -> None:
        spec = get("A103")
        self.assertEqual(spec["review"]["status"], "bga_checked")
        self.assertEqual(spec["review"]["unresolved_fields"], [])
        self.assertIsNotNone(spec["effects"])


if __name__ == "__main__":
    unittest.main()
