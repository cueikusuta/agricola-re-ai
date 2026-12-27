"""The consistency evidence must only count real card definitions."""
from __future__ import annotations

import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts import check_bga_card_status_consistency as checker  # noqa: E402
from scripts.card_impl_diff import collect_sources, index_cards  # noqa: E402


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


if __name__ == "__main__":
    unittest.main()
