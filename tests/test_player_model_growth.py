"""Regression tests for the issue #2118 Player-field audit."""

import contextlib
import io
import tempfile
import unittest
from pathlib import Path

from scripts.check_player_model_growth import (
    compare,
    extract_player_fields,
    load_allowlist,
    main,
    write_allowlist,
)

PLAYER = """\
pub struct Player {
    pub id: usize,
    /// Closing braces in comments are not a delimiter. }
    #[serde(default, skip_serializing_if = "Player::is_zero")]
    pub supply: Supply,
}

pub struct Other {
    pub ignore_me: usize,
}
"""


class PlayerGrowthTest(unittest.TestCase):
    def run_check(self, source, *, strict):
        with tempfile.TemporaryDirectory() as folder:
            model = Path(folder) / "model.rs"
            allowlist = Path(folder) / "allowlist.json"
            model.write_text(source, encoding="utf-8")
            write_allowlist(["id", "supply"], allowlist)
            args = ["--model", str(model), "--allowlist", str(allowlist)]
            if strict:
                args.append("--strict")
            output = io.StringIO()
            with contextlib.redirect_stdout(output), contextlib.redirect_stderr(output):
                status = main(args)
            return status, output.getvalue()

    def test_reads_only_player_in_source_order(self):
        self.assertEqual(extract_player_fields(PLAYER), ["id", "supply"])
        private = PLAYER.replace("    pub supply", "    pub(in crate::model) r#type: u8,\n    pub supply")
        self.assertEqual(extract_player_fields(private), ["id", "type", "supply"])

    def test_matches_checked_in_allowlist(self):
        self.assertFalse(any(compare(extract_player_fields(
            (Path(__file__).resolve().parents[1] / "src" / "model.rs").read_text(encoding="utf-8")
        ), load_allowlist()).values()))

    def test_additions_fail_regardless_of_visibility(self):
        for qualifier in ["", "pub ", "pub(crate) "]:
            source = PLAYER.replace("    pub supply", f"    {qualifier}card_extra: u8,\n    pub supply")
            with self.subTest(visibility=qualifier):
                status, report = self.run_check(source, strict=True)
                self.assertEqual(status, 1)
                self.assertIn("new fields not in the allowlist:\n  - card_extra", report)
                self.assertIn("card-shaped new fields (warning only):\n  - card_extra", report)
                self.assertEqual(self.run_check(source, strict=False)[0], 0)

    def test_removal_and_rename_fail(self):
        status, report = self.run_check(PLAYER.replace("    pub supply: Supply,\n", ""), strict=True)
        self.assertEqual(status, 1)
        self.assertIn("allowlisted fields missing from src/model.rs:\n  - supply", report)
        status, report = self.run_check(PLAYER.replace("pub supply", "pub renamed"), strict=True)
        self.assertEqual(status, 1)
        self.assertIn("  - supply", report)
        self.assertIn("  - renamed", report)

    def test_missing_or_invalid_player_does_not_pass_vacuously(self):
        for source in ["pub struct PlayerView {\n    pub id: u8\n}", "pub struct Player {"]:
            with self.subTest(source=source):
                self.assertEqual(self.run_check(source, strict=True)[0], 2)

    def test_matching_fixture_passes(self):
        self.assertEqual(self.run_check(PLAYER, strict=True)[0], 0)
