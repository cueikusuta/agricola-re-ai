"""Profile selection for Script test suites: card allowlist with fail-closed full fallback."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

from scripts.script_tests_profile import CARD_PATH_PATTERNS, classify_profile, main, resolve_profile

HEAD = "a" * 40


class ClassifyProfileTests(unittest.TestCase):
    def test_every_changed_file_in_the_card_allowlist_selects_card(self):
        files = [
            "data/bga-card-specs/E080.json",
            "src/cards/per_card/e080.rs",
            "src/registry.rs",
            "src/registry/cards.rs",
            "docs/card-catalog-ae-preliminary.csv",
            "build.rs",
        ]
        profile, outside = classify_profile(files)
        self.assertEqual(profile, "card")
        self.assertEqual(outside, [])

    def test_mixed_or_unknown_paths_fall_back_to_full(self):
        for files in (
            ["src/cards/per_card/a081.rs", "src/model.rs"],
            ["src/pending.rs"],
            ["web/index.html"],
            ["tests/test_sync_card_ledger.py"],
            [".github/workflows/script-tests.yml"],
            ["Cargo.toml"],
            ["docs/design.md"],
        ):
            with self.subTest(files=files):
                profile, outside = classify_profile(files)
                self.assertEqual(profile, "full")
                self.assertTrue(outside)

    def test_empty_file_list_falls_back_to_full(self):
        self.assertEqual(classify_profile([]), ("full", ["no changed files"]))
        self.assertEqual(classify_profile(["", "  "]), ("full", ["no changed files"]))

    def test_allowlist_does_not_cover_scripts_or_workflows(self):
        for pattern in CARD_PATH_PATTERNS:
            self.assertFalse(pattern.startswith(("scripts/", "tests/", ".github/", "web/")))


class ResolveProfileTests(unittest.TestCase):
    def _patch(self, meta_before, files, meta_after=None):
        meta_after = meta_after or meta_before

        def fake_check_output(command, *args, **kwargs):
            joined = " ".join(command)
            if "/files" in joined:
                return json.dumps(files)
            ResolveProfileTests.calls += 1
            return json.dumps(meta_before if ResolveProfileTests.calls == 1 else meta_after)

        return mock.patch.object(subprocess, "check_output", side_effect=fake_check_output)

    def setUp(self):
        ResolveProfileTests.calls = 0

    def test_card_profile_requires_complete_matching_file_listing(self):
        meta = {"head": {"sha": HEAD}, "changed_files": 1}
        with self._patch(meta, [[{"filename": "data/bga-card-specs/E080.json"}]]):
            self.assertEqual(resolve_profile("o/r", 7, HEAD), ("card", ""))

    def test_head_mismatch_and_count_mismatch_fall_back_to_full(self):
        good = {"head": {"sha": HEAD}, "changed_files": 2}
        cases = [
            ({"head": {"sha": "b" * 40}, "changed_files": 2}, [[{"filename": "data/x.json"}]]),
            (good, [[{"filename": "data/x.json"}]]),
            ({"head": {"sha": HEAD}, "changed_files": 0}, []),
            (good, [[{"filename": "data/x.json"}]], {"head": {"sha": "b" * 40}, "changed_files": 2}),
            (good, [[{"filename": "data/x.json"}, {"filename": "y.json"}]], {"head": {"sha": HEAD}, "changed_files": 1}),
        ]
        for case in cases:
            meta_before, files = case[0], case[1]
            meta_after = case[2] if len(case) > 2 else meta_before
            ResolveProfileTests.calls = 0
            with self.subTest(case=case), self._patch(meta_before, files, meta_after):
                profile, reason = resolve_profile("o/r", 7, HEAD)
                self.assertEqual(profile, "full")
                self.assertTrue(reason)

    def test_api_error_falls_back_to_full(self):
        with mock.patch.object(subprocess, "check_output", side_effect=RuntimeError("api down")):
            profile, reason = resolve_profile("o/r", 7, HEAD)
        self.assertEqual(profile, "full")
        self.assertIn("RuntimeError", reason)

    def test_cli_writes_profile_output(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            changed = base / "files.txt"
            changed.write_text("src/cards/per_card/e080.rs\n", encoding="utf-8")
            output = base / "out.txt"
            self.assertEqual(main(["--changed-files-file", str(changed), "--github-output", str(output)]), 0)
            self.assertIn("profile=card", output.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
