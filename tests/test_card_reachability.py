"""Tests for the card reachability audit (C4, Issue #2116)."""
import json
import tempfile
import unittest
from pathlib import Path

from scripts.audit_card_reachability import (
    collect_tree,
    load_known,
    scan,
    unknown_conflicts,
    _production,
)

ROOT = Path(__file__).resolve().parents[1]

REGISTRY = """\
use crate::cards::{verified_band_x_cards};

pub fn build_default_registry() -> Vec<String> {
    let mut out = vec![];
    out.extend(crate::cards::verified_band_x_cards());
    out.extend(crate::cards::verified_other_cards(2));
    out
}
"""

BAND = """\
pub fn verified_band_x_cards() -> Vec<CardDefinition> {
    vec![
        CardDefinition {
            id: "A001".to_owned(),
            kind: CardKind::MinorImprovement,
        },
        CardDefinition {
            id: "A002".to_owned(),
            kind: CardKind::MinorImprovement,
        },
    ]
}

#[cfg(test)]
mod tests {
    fn helper() -> CardDefinition {
        CardDefinition { id: "A099".to_owned(), kind: CardKind::MinorImprovement }
    }
}
"""

OTHER = """\
pub fn verified_other_cards(players: usize) -> Vec<CardDefinition> {
    let mut out = vec![];
    match players {
        2 => out.push(CardDefinition { id: "A003".to_owned(), kind: CardKind::Occupation }),
        3 => out.push(CardDefinition { id: "A003".to_owned(), kind: CardKind::Occupation }),
        _ => {}
    }
    out.extend(vec![
        CardDefinition { id: "A004".to_owned(), kind: CardKind::Occupation },
    ]);
    out
}

pub fn a004_helper_definition() -> CardDefinition {
    CardDefinition { id: "A004".to_owned(), kind: CardKind::Occupation }
}
"""

ORPHAN = """\
pub fn orphan_card() -> CardDefinition {
    CardDefinition { id: "A005".to_owned(), kind: CardKind::MinorImprovement }
}
"""

TEST_FILE = """\
#[test]
fn a001_is_played() {
    let mut game = Game::with_cards(Config::default(), card_set).unwrap();
    game.apply(Action { space: Space::MeetingPlace, detail: Detail::PlayMinor { card_id: "A001".into() } }).unwrap();
}
"""

LEDGER = """\
card_id,deck,kind,name_ja,name_en,action,cost,cost_alternative,prerequisite,printed_points,rating,goods,role,upgrade,ban,base_2016,bga_listed,bga_playable,bga_unimplemented,bga_implemented_at,eligible_2,eligible_3,eligible_4,source_url,source_language,checked_on,review_status,implementation_status
A001,A,minor_improvement,x,x,minor_improvement,none,none,none,0,1,,,none,no,yes,yes,no,2020/01/01,yes,yes,yes,,,2020-01-01,unverified,tested
A002,A,minor_improvement,x,x,minor_improvement,none,none,none,0,1,,,none,no,yes,yes,no,2020/01/01,yes,yes,yes,,,2020-01-01,unverified,not_started
A003,A,occupation,x,x,occupation,none,none,none,0,1,,,none,no,yes,yes,no,2020/01/01,yes,yes,yes,,,2020-01-01,unverified,implemented
A004,A,occupation,x,x,occupation,none,none,none,0,1,,,none,no,yes,yes,no,2020/01/01,yes,yes,yes,,,2020-01-01,unverified,not_started
A005,A,minor_improvement,x,x,minor_improvement,none,none,none,0,1,,,none,no,yes,yes,no,2020/01/01,yes,yes,yes,,,2020-01-01,unverified,not_started
"""


def build_tree(root: Path) -> Path:
    files = {
        "src/registry.rs": REGISTRY,
        "src/cards/band_x.rs": BAND,
        "src/cards/other.rs": OTHER,
        "src/orphan_ops.rs": ORPHAN,
        "tests/t_a001.rs": TEST_FILE,
        "data/bga-card-base-ledger.csv": LEDGER,
        "data/card-reachability-known-conflicts.json": json.dumps(
            {"version": 1, "known": [{"id": "A004", "reason": "fixture"}]}
        ),
    }
    for name, text in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
    return root


class ReachabilityFixtureTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = build_tree(Path(self.tmp.name))
        sources, tests = collect_tree(self.root)
        self.report = scan(
            _production(sources),
            tests,
            {"A001": "tested", "A002": "not_started", "A003": "implemented", "A004": "not_started", "A005": "not_started"},
        )

    def tearDown(self):
        self.tmp.cleanup()

    def test_states(self):
        ids = self.report["ids"]
        self.assertEqual(ids["A001"]["state"], "defined")
        self.assertEqual(ids["A002"]["state"], "defined")
        self.assertEqual(ids["A003"]["state"], "defined")  # per-player-count arms are one site
        self.assertEqual(ids["A005"]["state"], "orphan_definition")
        self.assertNotIn("A099", ids)  # #[cfg(test)] definition is not production

    def test_per_player_count_definition_is_not_a_conflict(self):
        self.assertNotIn("A003", self.report["conflicts"])

    def test_duplicate_site_is_a_conflict(self):
        self.assertIn("A004", self.report["conflicts"])
        self.assertEqual(
            sorted(self.report["conflicts"]["A004"]["sites"]),
            ["src/cards/other.rs::a004_helper_definition", "src/cards/other.rs::verified_other_cards"],
        )

    def test_integration_tested_requires_a_production_driver(self):
        self.assertTrue(self.report["ids"]["A001"]["integration_tested"])
        self.assertFalse(self.report["ids"]["A002"]["integration_tested"])

    def test_unknown_conflict_detection(self):
        known = load_known(self.root / "data" / "card-reachability-known-conflicts.json")
        self.assertEqual(unknown_conflicts(self.report, known), {})

    def test_ledger_crosstab_counts_defined_only(self):
        self.assertEqual(self.report["ledger_of_defined"], {"implemented": 1, "not_started": 2, "tested": 1})


class ReachabilityRepositoryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sources, tests = collect_tree(ROOT)
        from scripts.audit_card_reachability import load_ledger

        cls.report = scan(_production(sources), tests, load_ledger(ROOT / "data" / "bga-card-base-ledger.csv"))

    def test_every_ledger_id_is_classified(self):
        self.assertEqual(self.report["counts"]["total_ids"], 840)
        states = {entry["state"] for entry in self.report["ids"].values()}
        self.assertLessEqual(states, {"defined", "orphan_definition", "reference_only"})

    def test_known_conflicts_only(self):
        known = load_known()
        self.assertEqual(unknown_conflicts(self.report, known), {})
        self.assertEqual(set(self.report["conflicts"]), known)

    def test_defined_is_a_strict_subset_of_all_ids(self):
        counts = self.report["counts"]
        self.assertEqual(
            counts["defined"] + counts["orphan_definition"] + counts["reference_only"],
            counts["total_ids"],
        )
        self.assertGreater(counts["defined"], 300)


if __name__ == "__main__":
    unittest.main()
