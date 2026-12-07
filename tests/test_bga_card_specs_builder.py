"""Guard the BGA card-spec builder (Issue #202).

The committed ``data/bga-card-specs`` / ``data/bga-card-tests`` files are the
deliverable; ``scripts/build_bga_card_specs.py`` is the reproducible authoring
form.  These tests fail when the two drift apart, when a table entry loses its
test contract, or when the contract validator reports an error.
"""
from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC_DIR = ROOT / "data" / "bga-card-specs"
TEST_DIR = ROOT / "data" / "bga-card-tests"


def load_builder():
    spec = importlib.util.spec_from_file_location(
        "build_bga_card_specs", ROOT / "scripts" / "build_bga_card_specs.py"
    )
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class BuilderTest(unittest.TestCase):
    def setUp(self) -> None:
        self.builder = load_builder()

    def test_regeneration_matches_committed_files(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            self.builder.SPECS = Path(tmp) / "specs"
            self.builder.TESTS = Path(tmp) / "tests"
            code = self.builder.main(["build_bga_card_specs.py", "--force"])
            self.assertEqual(code, 0)
            migrated = self.builder.rust_scenario_migrated_cards()
            for card_id in self.builder.CARDS:
                built_spec = self.builder.SPECS / f"{card_id}.json"
                committed_spec = SPEC_DIR / f"{card_id}.json"
                self.assertTrue(built_spec.exists(), f"{card_id}: builder produced no spec")
                self.assertTrue(committed_spec.exists(), f"{card_id}: committed spec is missing")
                self.assertEqual(
                    json.loads(built_spec.read_text(encoding="utf-8")),
                    json.loads(committed_spec.read_text(encoding="utf-8")),
                    f"{card_id}: committed spec differs from the builder output",
                )
                built_test = self.builder.TESTS / f"{card_id}.json"
                committed_test = TEST_DIR / f"{card_id}.json"
                if card_id in migrated:
                    self.assertFalse(
                        built_test.exists(),
                        f"{card_id}: builder must not regenerate retired test JSON",
                    )
                    self.assertFalse(
                        committed_test.exists(),
                        f"{card_id}: retired test JSON must stay deleted",
                    )
                else:
                    self.assertTrue(built_test.exists(), f"{card_id}: builder produced no test")
                    self.assertTrue(committed_test.exists(), f"{card_id}: committed test is missing")
                    self.assertEqual(
                        json.loads(built_test.read_text(encoding="utf-8")),
                        json.loads(committed_test.read_text(encoding="utf-8")),
                        f"{card_id}: committed test differs from the builder output",
                    )

    def test_every_card_has_referenced_tests(self) -> None:
        migrated = self.builder.rust_scenario_migrated_cards()
        for card_id, entry in self.builder.CARDS.items():
            ids = [case["id"] for case in entry["tests"]]
            self.assertTrue(ids, f"{card_id}: no test cases")
            self.assertEqual(len(ids), len(set(ids)), f"{card_id}: duplicate test id")
            for case in entry["tests"]:
                self.assertTrue(
                    case["id"].startswith(card_id), f"{card_id}: test id {case['id']}"
                )
                self.assertIn(
                    case["scope"],
                    (
                        "effect_only",
                        "legal_play",
                        "integration",
                        "saved_replay",
                        "privacy",
                    ),
                )
            if card_id in migrated:
                self.assertFalse(
                    (TEST_DIR / f"{card_id}.json").exists(),
                    f"{card_id}: migrated card should not retain test JSON",
                )
            else:
                self.assertEqual(
                    sorted(ids),
                    sorted(
                        json.loads(
                            (TEST_DIR / f"{card_id}.json").read_text(encoding="utf-8")
                        )["cases"][i]["id"]
                        for i in range(len(ids))
                    ),
                )

    def test_contract_validator_passes(self) -> None:
        result = subprocess.run(
            [sys.executable, str(ROOT / "scripts" / "validate_bga_card_specs.py")],
            capture_output=True,
            text=True,
            cwd=ROOT,
        )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)

    def test_raw_text_prerequisite_stays_fail_closed(self) -> None:
        """A `raw_text` prerequisite cannot be evaluated, so the card must
        never claim to be resolved.

        docs/bga-card-effect-vocabulary.md rule 5 / the `raw_text` predicate
        row require `review.status == needs_resolution` for such a card; a
        `bga_checked` record would tell the engine the effect is settled while
        the play gate is still unimplementable.
        """
        offenders = []
        for path in sorted(SPEC_DIR.glob("*.json")):
            spec = json.loads(path.read_text(encoding="utf-8"))
            prerequisites = spec.get("play", {}).get("prerequisites") or []
            if not any(p.get("predicate") == "raw_text" for p in prerequisites):
                continue
            if spec["review"]["status"] != "needs_resolution":
                offenders.append((spec["card_id"], spec["review"]["status"]))
        self.assertEqual(offenders, [], "raw_text prerequisite cards must be needs_resolution")


if __name__ == "__main__":
    unittest.main()
