"""Guard the BGA card-spec builder (Issue #202).

The committed ``data/bga-card-specs`` / ``data/bga-card-tests`` files are the
deliverable; ``scripts/build_bga_card_specs.py`` is the reproducible authoring
form.  These tests fail when the two drift apart, when a table entry loses its
test contract, or when the contract validator reports an error.
"""
from __future__ import annotations

from contextlib import redirect_stderr, redirect_stdout
import importlib.util
from io import StringIO
import json
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "scripts"
if str(SCRIPTS) not in sys.path:
    sys.path.insert(0, str(SCRIPTS))
SPEC_DIR = ROOT / "data" / "bga-card-specs"
TEST_DIR = ROOT / "data" / "bga-card-tests"

from validate_bga_card_specs import run as run_validator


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
        stream = StringIO()
        with redirect_stdout(stream), redirect_stderr(stream):
            code = run_validator()
        self.assertEqual(code, 0, stream.getvalue())


if __name__ == "__main__":
    unittest.main()
