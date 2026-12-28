from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from scripts.run_script_tests import CARD_PROFILE, FULL_ONLY_REASONS, ROOT, collect, unclassified_modules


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

    def test_every_test_module_is_classified_card_or_full_only(self):
        names = sorted(path.stem[5:] for path in (ROOT / "tests").glob("test_*.py"))
        self.assertEqual(unclassified_modules(names), [])
        self.assertEqual(
            set(CARD_PROFILE) & set(FULL_ONLY_REASONS),
            set(),
            "a module must not be both card and full-only",
        )
        self.assertEqual(
            set(CARD_PROFILE) | set(FULL_ONLY_REASONS),
            set(names),
            "classification must name exactly the current test modules",
        )

    def test_unclassified_new_module_is_rejected(self):
        self.assertEqual(unclassified_modules(["brand_new_feature"]), ["brand_new_feature"])

    def test_workflow_selects_card_profile_only_through_the_allowlist_script(self):
        workflow = (ROOT / ".github" / "workflows" / "script-tests.yml").read_text(encoding="utf-8")
        self.assertIn("scripts/script_tests_profile.py", workflow)
        self.assertIn('--expected-head "${{ github.event.pull_request.head.sha }}"', workflow)
        self.assertIn("steps.select.outputs.profile || 'full'", workflow)
        self.assertNotIn("dorny/paths-filter", workflow)
