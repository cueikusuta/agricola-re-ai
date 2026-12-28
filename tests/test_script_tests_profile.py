"""Profile selection for Script test suites: card allowlist with fail-closed full fallback."""
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

from scripts.script_tests_profile import CARD_PATH_PATTERNS, classify_profile, main, resolve_profile

HEAD = "a" * 40
BASE = "c" * 40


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

    def test_empty_or_malformed_file_list_falls_back_to_full(self):
        self.assertEqual(classify_profile([]), ("full", ["no changed files"]))
        profile, reason = classify_profile(["", "  "])
        self.assertEqual(profile, "full")
        self.assertTrue(reason)
        for bad in (
            "data/bga-card-specs/E080.json\nprofile=card",
            "data/bad\rname",
            "data/nul\x00name",
            " data/bga-card-specs/E080.json",
            "data/bga-card-specs/E080.json ",
            "data\\bga-card-specs\\E080.json",
            "/data/bga-card-specs/E080.json",
            "data/../src/model.rs",
            "data/card file.json",
        ):
            with self.subTest(path=bad):
                profile, outside = classify_profile([bad])
                self.assertEqual(profile, "full")
                self.assertTrue(outside)
                self.assertNotIn("\n", json.dumps(outside))

    def test_allowlist_does_not_cover_scripts_or_workflows(self):
        for pattern in CARD_PATH_PATTERNS:
            self.assertFalse(pattern.startswith(("scripts/", "tests/", ".github/", "web/")))


class ResolveProfileTests(unittest.TestCase):
    def _patch(self, meta_before, entries, meta_after=None):
        meta_after = meta_after or meta_before
        state = {"calls": 0}

        def fake_check_output(command, *args, **kwargs):
            joined = " ".join(command)
            if "/files" in joined:
                return json.dumps(entries)
            state["calls"] += 1
            return json.dumps(meta_before if state["calls"] == 1 else meta_after)

        return mock.patch.object(subprocess, "check_output", side_effect=fake_check_output)

    @staticmethod
    def _meta(head=HEAD, base_sha=BASE, base_ref="main", count=1):
        return {
            "head": {"sha": head},
            "base": {"sha": base_sha, "ref": base_ref},
            "changed_files": count,
        }

    def test_card_profile_requires_complete_matching_head_and_base(self):
        with self._patch(self._meta(), [[{"filename": "data/bga-card-specs/E080.json"}]]):
            self.assertEqual(resolve_profile("o/r", 7, HEAD, BASE, "main"), ("card", ""))

    def test_identity_and_count_mismatches_fall_back_to_full(self):
        card_entry = [[{"filename": "data/x.json"}]]
        cases = [
            (self._meta(head="b" * 40), card_entry, self._meta()),
            (self._meta(base_sha="d" * 40), card_entry, self._meta()),
            (self._meta(base_ref="release"), card_entry, self._meta()),
            (self._meta(count=2), card_entry, self._meta(count=2)),
            (self._meta(count=0), [], self._meta(count=0)),
            (self._meta(), card_entry, self._meta(head="b" * 40)),
            (self._meta(), card_entry, self._meta(base_sha="d" * 40)),
            (self._meta(), card_entry, self._meta(count=3)),
        ]
        for meta_before, entries, meta_after in cases:
            with self.subTest(meta_before=meta_before, meta_after=meta_after):
                with self._patch(meta_before, entries, meta_after):
                    profile, reason = resolve_profile("o/r", 7, HEAD, BASE, "main")
                    self.assertEqual(profile, "full")
                    self.assertTrue(reason)

    def test_rename_from_outside_the_allowlist_falls_back_to_full(self):
        entries = [[{
            "filename": "data/bga-card-specs/E080.json",
            "previous_filename": "docs/notes.md",
            "status": "renamed",
        }]]
        with self._patch(self._meta(), entries):
            profile, reason = resolve_profile("o/r", 7, HEAD, BASE, "main")
        self.assertEqual(profile, "full")
        self.assertIn("docs/notes.md", reason)

    def test_rename_inside_the_allowlist_stays_card(self):
        entries = [[{
            "filename": "data/bga-card-specs/E080.json",
            "previous_filename": "data/bga-card-specs/E080-old.json",
            "status": "renamed",
        }]]
        with self._patch(self._meta(), entries):
            self.assertEqual(resolve_profile("o/r", 7, HEAD, BASE, "main"), ("card", ""))

    def test_renamed_entry_without_previous_filename_falls_back_to_full(self):
        entries = [[{"filename": "data/bga-card-specs/E080.json", "status": "renamed"}]]
        with self._patch(self._meta(), entries):
            profile, reason = resolve_profile("o/r", 7, HEAD, BASE, "main")
        self.assertEqual(profile, "full")
        self.assertIn("previous_filename", reason)

    def test_api_error_falls_back_to_full(self):
        with mock.patch.object(subprocess, "check_output", side_effect=RuntimeError("api down")):
            profile, reason = resolve_profile("o/r", 7, HEAD, BASE, "main")
        self.assertEqual(profile, "full")
        self.assertIn("RuntimeError", reason)

    def test_cli_writes_only_the_profile_enum_to_step_output(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            changed = base / "files.txt"
            changed.write_text("src/cards/per_card/e080.rs\n", encoding="utf-8")
            output = base / "out.txt"
            self.assertEqual(main(["--changed-files-file", str(changed), "--github-output", str(output)]), 0)
            lines = output.read_text(encoding="utf-8").splitlines()
            self.assertEqual(lines, ["profile=card"])

    def test_cli_does_not_forward_newline_paths_to_step_output(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            changed = base / "files.txt"
            changed.write_text("data/bad\nprofile=card\n", encoding="utf-8")
            output = base / "out.txt"
            self.assertEqual(main(["--changed-files-file", str(changed), "--github-output", str(output)]), 0)
            self.assertEqual(output.read_text(encoding="utf-8").splitlines(), ["profile=full"])


if __name__ == "__main__":
    unittest.main()
