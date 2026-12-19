"""Tests for the Player field growth gate (C3a, Issue #2118)."""
import json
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

ROOT = Path(__file__).resolve().parents[1]

STRUCT = """\
pub struct Player {
    pub id: usize,
    /// Fences permanently paid.
    #[serde(default, skip_serializing_if = "Player::fences_paid_is_zero")]
    pub fences_paid: u32,
    pub supply: Supply,
}

pub struct PlayerView {
    pub id: usize,
}
"""

NESTED = """\
pub struct Player {
    pub id: usize,
    pub nested: Vec<Cell>,
}
"""


class ExtractFieldsTest(unittest.TestCase):
    def test_extracts_only_the_player_struct(self):
        self.assertEqual(extract_player_fields(STRUCT), ["id", "fences_paid", "supply"])

    def test_ignores_nested_braces_inside_types(self):
        self.assertEqual(extract_player_fields(NESTED), ["id", "nested"])

    def test_missing_struct_is_an_error(self):
        with self.assertRaises(ValueError):
            extract_player_fields("pub struct Other { pub id: usize }")


class CompareTest(unittest.TestCase):
    def test_no_change(self):
        result = compare(["id", "supply"], ["id", "supply"])
        self.assertEqual(result, {"added": [], "removed": [], "suspicious": []})

    def test_added_card_field_is_suspicious(self):
        result = compare(["id", "has_homekeeper"], ["id"])
        self.assertEqual(result["added"], ["has_homekeeper"])
        self.assertEqual(result["suspicious"], ["has_homekeeper"])

    def test_removed_field_is_reported(self):
        result = compare(["id"], ["id", "supply"])
        self.assertEqual(result["removed"], ["supply"])


class CliTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.model = self.root / "model.rs"
        self.model.write_text(STRUCT, encoding="utf-8")
        self.allow = self.root / "allow.json"
        write_allowlist(["id", "fences_paid", "supply"], self.allow)

    def tearDown(self):
        self.tmp.cleanup()

    def test_strict_passes_on_matching_allowlist(self):
        self.assertEqual(main(["--model", str(self.model), "--allowlist", str(self.allow), "--strict"]), 0)

    def test_strict_fails_on_new_field(self):
        self.model.write_text(STRUCT.replace("    pub supply", "    pub card_x: u8,\n    pub supply"), encoding="utf-8")
        self.assertEqual(main(["--model", str(self.model), "--allowlist", str(self.allow), "--strict"]), 1)

    def test_non_strict_warns_only(self):
        self.model.write_text(STRUCT.replace("    pub supply", "    pub card_x: u8,\n    pub supply"), encoding="utf-8")
        self.assertEqual(main(["--model", str(self.model), "--allowlist", str(self.allow)]), 0)

    def test_update_writes_current_model(self):
        self.model.write_text(STRUCT.replace("    pub supply", "    pub card_x: u8,\n    pub supply"), encoding="utf-8")
        self.assertEqual(main(["--model", str(self.model), "--allowlist", str(self.allow), "--update"]), 0)
        self.assertEqual(load_allowlist(self.allow), ["id", "fences_paid", "card_x", "supply"])

    def test_json_report(self):
        self.assertEqual(
            main(["--model", str(self.model), "--allowlist", str(self.allow), "--json"]),
            0,
        )


class RepositoryTest(unittest.TestCase):
    def test_current_model_matches_the_allowlist(self):
        self.assertEqual(main(["--strict"]), 0)

    def test_allowlist_has_every_field_once(self):
        fields = load_allowlist(ROOT / "data" / "player-model-allowlist.json")
        self.assertEqual(len(fields), len(set(fields)))
        self.assertEqual(fields, extract_player_fields((ROOT / "src" / "model.rs").read_text(encoding="utf-8")))
        self.assertEqual(json.loads((ROOT / "data" / "player-model-allowlist.json").read_text())["version"], 1)


if __name__ == "__main__":
    unittest.main()
