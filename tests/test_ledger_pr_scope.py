"""Card scope extraction from PR metadata for ledger drift reporting."""
import contextlib
import importlib.util
import io
from pathlib import Path
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("ledger_pr_scope", ROOT / "scripts" / "ledger_pr_scope.py")
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


class LedgerPrScopeTests(unittest.TestCase):
    def test_body_card_lines_union_case_and_ignore_placeholder(self):
        body = "Card: a001, B002\nCard: <E126>\nnot a card: C003\nCard: B002\n"
        self.assertEqual(module.cards_from_body(body), {"A001", "B002"})

    def test_changed_files_extract_ids_from_paths(self):
        changed = [
            "src/cards/per_card/a046.rs",
            "data/bga-card-specs/b138.json",
            "tests/a142_a147_a160_condition_parity.rs",
            "src/cards/band_a.rs",
            "docs/design.md",
            "",
        ]
        self.assertEqual(module.cards_from_changed_files(changed), {"A046", "B138", "A142", "A147", "A160"})

    def test_extract_cards_sorts_and_deduplicates(self):
        body = "Card: A001, B002\n"
        changed = ["data/bga-card-specs/a001.json", "tests/test_ledger_sync_ci_gate.py"]
        self.assertEqual(module.extract_cards(body, changed), ["A001", "B002"])

    def test_cli_prints_comma_separated_scope(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            body = base / "body.md"
            files = base / "files.txt"
            body.write_text("Card: A001\n", encoding="utf-8")
            files.write_text("src/cards/per_card/b002.rs\n", encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(module.main(["--body-file", str(body), "--changed-files-file", str(files)]), 0)
            self.assertEqual(out.getvalue().strip(), "A001,B002")


if __name__ == "__main__":
    unittest.main()
