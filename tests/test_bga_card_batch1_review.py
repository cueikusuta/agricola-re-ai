"""Focused schema-level regressions for Issue #226 batch 1 review fixes.

These contracts are not substitutes for an executable card-effects engine.
"""
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


def data(kind: str, card: str) -> dict:
    return json.loads((ROOT / "data" / kind / f"{card}.json").read_text(encoding="utf-8"))


class Batch1ReviewTest(unittest.TestCase):
    def test_work_certificate_uses_post_action_remaining_piles(self) -> None:
        spec = data("bga-card-specs", "A082")
        self.assertEqual(spec["effects"][0]["trigger"], "after_worker_space")
        self.assertEqual(spec["effects"][0]["snapshot"], "after_event")
        cases = {case["id"]: case for case in data("bga-card-tests", "A082")["cases"]}
        boundary = cases["A082-boundary"]
        self.assertEqual(boundary["setup"]["accumulation_counts"]["reed_bank"], 5)
        self.assertEqual(boundary["expected"]["reed_bank_count_after"], 0)
        self.assertEqual(boundary["expected"]["owner_reed_delta"], 5)
        self.assertEqual(boundary["expected"]["owner_wood_delta"], 1)
        self.assertEqual(cases["A082-normal-action-drains-space"]["expected"]
                         ["take_1_from_accumulation"], None)

    def test_work_certificate_keeps_the_space_event_after_its_retrigger(self) -> None:
        """A082 must not re-count the goods its own trigger just collected.

        The contract-level pin: the spec records a single ``after_worker_space``
        effect with ``snapshot=after_event``, and the contract keeps the
        "action drains the space" boundary case (Issue #423 re-check).
        """
        spec = data("bga-card-specs", "A082")
        triggers = [effect["trigger"] for effect in spec["effects"]]
        self.assertEqual(triggers, ["after_worker_space"])
        self.assertEqual(spec["effects"][0]["frequency"], "every_use")
        cases = data("bga-card-tests", "A082")["cases"]
        draining = next(c for c in cases if c["id"] == "A082-normal-action-drains-space")
        self.assertEqual(draining["setup"]["accumulation_counts"]["reed_bank"], 5)
        self.assertEqual(draining["expected"]["reed_bank_count_after"], 0)

    def test_clearing_spade_anytime_contract_finalized_with_v10_foundation(self) -> None:
        spec = data("bga-card-specs", "A071")
        self.assertEqual(spec["review"]["status"], "bga_checked")
        self.assertEqual(spec["review"]["implementation_status"], "tested")
        self.assertEqual(spec["review"]["unresolved_fields"], [])
        self.assertEqual(spec["effects"][0]["trigger"], "anytime")
        self.assertEqual(
            spec["effects"][0]["steps"][0]["params"]["kind"],
            "move_crop_between_fields",
        )


if __name__ == "__main__":
    unittest.main()
