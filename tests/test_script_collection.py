from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from scripts.run_script_tests import CARD_PROFILE, collect, ROOT


class CollectionTests(unittest.TestCase):
    def test_misplaced_empty_and_below_floor(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(sys, "path", sys.path.copy()):
            root = Path(folder)
            (root / "scripts").mkdir()
            (root / "tests").mkdir()
            with self.assertRaisesRegex(ValueError, "only 0"):
                collect(root)
            file = root / "scripts/test_orphan_example.py"
            file.touch()
            with self.assertRaisesRegex(ValueError, "move tests"):
                collect(root)
            file.rename(root / "tests" / file.name)
            self.addCleanup(sys.modules.pop, file.stem, None)
            with self.assertRaisesRegex(ValueError, "no tests collected"):
                collect(root)

    def test_card_profile_selects_exactly_the_declared_modules(self):
        def flatten(suite):
            for item in suite:
                if isinstance(item, unittest.TestSuite):
                    yield from flatten(item)
                else:
                    yield item

        suite = collect(ROOT, profile="card")
        modules = {case.__class__.__module__ for case in flatten(suite)}
        self.assertEqual(modules, {f"test_{name}" for name in CARD_PROFILE})
        self.assertGreater(suite.countTestCases(), 40)

    def test_card_profile_fails_closed_when_a_module_is_missing(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "scripts").mkdir()
            (root / "tests").mkdir()
            with self.assertRaisesRegex(ValueError, "card profile module missing"):
                collect(root, profile="card")

    def test_workflow_selects_card_profile_only_for_card_paths(self):
        workflow = (ROOT / ".github" / "workflows" / "script-tests.yml").read_text(encoding="utf-8")
        self.assertIn("dorny/paths-filter@v4", workflow)
        self.assertIn("scripts/run_script_tests.py -v --profile", workflow)
        filter_block = workflow.split("filters: |", 1)[1].split("      - name: Select test profile", 1)[0]
        for path in ("'scripts/**'", "'tests/**'", "'Cargo.toml'", "'.github/**'"):
            self.assertIn(path, filter_block)
        trigger = workflow.split("  pull_request:\n", 1)[1].split("  workflow_dispatch:", 1)[0]
        for path in ("'data/**'", "'src/cards/**'", "'src/registry.rs'"):
            self.assertIn(path, trigger)
