"""The consistency evidence must only count real card definitions."""
from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts import check_bga_card_status_consistency as checker  # noqa: E402
from scripts.card_impl_diff import (  # noqa: E402
    collect_per_card_sources,
    collect_sources,
    index_cards,
)


class DefinitionAlignmentTest(unittest.TestCase):
    def test_defined_ids_match_parsed_card_definitions(self):
        definitions, _registry = index_cards(collect_sources())
        parsed = {definition["card_id"] for definition in definitions}
        defined = set(checker.SourceIndex().defined)
        self.assertEqual(defined, parsed)

    def test_ops_mentions_are_not_definition_evidence(self):
        # A100 is now a real per-card definition; the experimental cluster set
        # must re-export it from src/cards/per_card/a100.rs rather than carry a
        # second literal definition.
        index = checker.SourceIndex()
        self.assertIn("src/cards/per_card/a100.rs", index.defined["A100"])


class StaticAnalysisCacheTests(unittest.TestCase):
    """Content-keyed memoization must never hide a changed source tree."""

    def test_source_index_recomputes_when_a_source_file_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            src = root / "src"
            integration = root / "tests"
            src.mkdir()
            integration.mkdir()
            card = src / "card.rs"
            card.write_text('const ID: &str = "A001";\n', encoding="utf-8")
            first = checker.SourceIndex(src=src, integration=integration)
            self.assertIn("A001", first.defined)
            card.write_text('const ID: &str = "B002";\n', encoding="utf-8")
            second = checker.SourceIndex(src=src, integration=integration)
            self.assertNotIn("A001", second.defined)
            self.assertIn("B002", second.defined)

    def test_source_index_recomputes_when_an_integration_test_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            src = root / "src"
            integration = root / "tests"
            src.mkdir()
            integration.mkdir()
            test_file = integration / "a001_storage.rs"
            test_file.write_text("#[test]\nfn a001_placed() {}\n", encoding="utf-8")
            first = checker.SourceIndex(src=src, integration=integration)
            self.assertIn("tests/a001_storage.rs::a001_placed", first.tested["A001"])
            test_file.write_text("#[test]\nfn b002_placed() {}\n", encoding="utf-8")
            second = checker.SourceIndex(src=src, integration=integration)
            self.assertNotIn("tests/a001_storage.rs::a001_placed", second.tested["A001"])
            self.assertEqual(second.tested["A001"], ["tests/a001_storage.rs::<file>"])
            self.assertIn("tests/a001_storage.rs::b002_placed", second.tested["B002"])

    def test_index_cards_recomputes_when_source_content_changes(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            source = root / "A099.rs"
            template = (
                "pub fn card_definition() -> CardDefinition {{\n"
                "    CardDefinition {{ id: \"{card_id}\".to_owned(), kind: CardKind::Occupation,\n"
                "        cost: vec![], points: 0, effects: vec![] }}\n"
                "}}\n"
            )
            source.write_text(template.format(card_id="A099"), encoding="utf-8")
            rows, _ = index_cards(collect_per_card_sources(root))
            self.assertEqual([row["card_id"] for row in rows], ["A099"])
            source.write_text(template.format(card_id="B099"), encoding="utf-8")
            rows, _ = index_cards(collect_per_card_sources(root))
            self.assertEqual([row["card_id"] for row in rows], ["B099"])


if __name__ == "__main__":
    unittest.main()
