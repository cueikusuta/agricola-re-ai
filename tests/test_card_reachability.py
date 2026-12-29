"""Tests for the card reachability audit (C4, Issue #2116)."""
import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path

from scripts.audit_card_reachability import (
    collect_tree,
    compare_runtime,
    load_ledger,
    main,
    load_known,
    scan,
    unknown_conflicts,
    _production,
)
from scripts.card_impl_diff import collect_sources, index_cards
from scripts.per_card_audit_sources import (
    registered_direct_per_card_routes,
    registered_per_card_pool,
    registered_per_card_routes,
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
card_id,implementation_status
A001,tested
A002,not_started
A003,implemented
A004,not_started
A005,not_started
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

    def test_per_card_registration_follows_the_live_chain(self):
        registry = REGISTRY.replace("verified_band_x_cards", "verified_band_a_cards")
        chain = ".chain(crate::cards::all_per_card_definitions())"
        band_a = "pub fn verified_band_a_cards() -> Vec<CardDefinition> {\n" + (
            f"    vec![].into_iter(){chain}.collect()\n}}\n"
        )
        one_card = 'fn card_definition() -> CardDefinition {\n    CardDefinition { id: "A099" }\n}'
        sources = {
            "src/registry.rs": registry,
            "src/cards/band_a.rs": band_a,
            "src/cards/other.rs": OTHER,
            "src/cards/per_card/A099.rs": one_card,
            "src/cards/per_card/mod.rs": one_card.replace("A099", "A098"),
            "src/cards/per_card/subdir/A097.rs": one_card.replace("A099", "A097"),
            "src/cards/per_card/A096.rs": one_card.replace("A099", "A096").replace(
                "card_definition", "helper_definition"
            ),
        }
        report = scan(_production(sources), {}, {})
        self.assertEqual(report["ids"]["A099"]["defined_in"], ["src/cards/per_card/A099.rs"])
        for card_id in ("A096", "A097", "A098"):
            self.assertEqual(report["ids"][card_id]["state"], "orphan_definition")

        # A same-name call outside the registered band function is not a route.
        sources["src/cards/band_a.rs"] = band_a.replace(chain, "") + (
            f"fn helper() {{ vec![].into_iter(){chain}.collect(); }}\n"
        )
        self.assertEqual(scan(_production(sources), {}, {})["ids"]["A099"]["state"], "orphan_definition")

        # A discarded temporary inside the correct function is not its return value.
        sources["src/cards/band_a.rs"] = (
            "pub fn verified_band_a_cards() -> Vec<CardDefinition> {\n"
            f"    let _unused = vec![].into_iter(){chain}.collect();\n"
            "    vec![]\n}\n"
        )
        self.assertEqual(scan(_production(sources), {}, {})["ids"]["A099"]["state"], "orphan_definition")

    def test_per_card_registration_ignores_an_uncalled_registry_helper(self):
        sources = {
            "src/registry.rs": REGISTRY.replace(
                "    out.extend(crate::cards::verified_band_x_cards());\n", ""
            ) + "\nfn unused() { let _ = crate::cards::verified_band_a_cards(); }\n",
            "src/cards/other.rs": OTHER,
            "src/cards/band_a.rs": (
                "pub fn verified_band_a_cards() -> Vec<CardDefinition> {\n"
                "    vec![].into_iter().chain(crate::cards::all_per_card_definitions()).collect()\n}\n"
            ),
            "src/cards/per_card/A099.rs": (
                'fn card_definition() -> CardDefinition {\n    CardDefinition { id: "A099" }\n}'
            ),
        }
        report = scan(_production(sources), {}, {})
        self.assertNotIn("verified_band_a_cards", report["registry_collectors"])
        self.assertEqual(report["ids"]["A099"]["state"], "orphan_definition")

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


    def test_check_rejects_duplicate_in_unlisted_file(self):
        with contextlib.redirect_stdout(io.StringIO()):
            self.assertEqual(main(["--root", str(self.root), "--check"]), 0)
        self.root.joinpath("src/second.rs").write_text(ORPHAN, encoding="utf-8")
        diagnostics = io.StringIO()
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(diagnostics):
            self.assertEqual(main(["--root", str(self.root), "--check"]), 1)
        self.assertIn("unexpected duplicate definitions: A005", diagnostics.getvalue())

    def test_m10_report_classifies_differences_without_failing_check(self):
        runtime = self.root / "m10.json"
        runtime.write_text(json.dumps({"defined_card_ids": ["A006", "A002", "A001"]}), encoding="utf-8")
        stdout = io.StringIO()
        markdown = self.root / "report.md"
        with contextlib.redirect_stdout(stdout):
            self.assertEqual(
                main([
                    "--root", str(self.root), "--check", "--json",
                    "--runtime-report", str(runtime), "--markdown", str(markdown),
                ]),
                0,
            )
        self.assertEqual(json.loads(stdout.getvalue())["runtime_comparison"], {
            "shared": 2, "static_only": ["A003", "A004"], "runtime_only": ["A006"],
        })
        self.assertIn("実行時のみ: A006", markdown.read_text(encoding="utf-8"))

    def test_malformed_runtime_reports_are_rejected(self):
        for payload in ({}, {"defined_card_ids": ["A001", "A001"]}, {"defined_card_ids": [1]}):
            with self.subTest(payload=payload):
                with self.assertRaisesRegex(ValueError, "defined_card_ids"):
                    compare_runtime(self.report, payload)


class PerCardFilterTest(unittest.TestCase):
    pool = "verified_band_d_cards"

    def routes(self, predicate, suffix=""):
        source = (
            f"pub fn {self.pool}() -> Vec<CardDefinition> {{\n"
            "    vec![].into_iter().chain(crate::cards::all_per_card_definitions()\n"
            f"        .into_iter().filter(|card| {predicate}){suffix},\n"
            "    ).collect()\n}\n"
        )
        sources = {"src/cards/band_d.rs": source}
        self.assertIsNone(registered_per_card_pool(sources, {self.pool}))
        return registered_per_card_routes(sources, {self.pool})

    def test_exact_id_disjunction(self):
        for predicate, expected in (
            ('card.id == "D056" || card.id == "D114"', {"D056", "D114"}),
            ('''{
                ((card.id == "D056") ||
                    (card.id == "D114" || (card.id == "D009")))
            }''', {"D056", "D114", "D009"}),
        ):
            with self.subTest(predicate=predicate):
                route, = self.routes(predicate)
                self.assertEqual(route.required_ids, expected)
                for card_id in expected:
                    self.assertTrue(route.covers(card_id))
                self.assertFalse(route.covers("D055"))

    def test_conjunction_keeps_prefix_and_exclusions(self):
        route, = self.routes('''!card.id.starts_with('C') && card.id != "D056" && card.id != "D114"''')
        self.assertTrue(route.covers("D055"))
        for card_id in ("C010", "D056", "D114"):
            self.assertFalse(route.covers(card_id))

    def test_contradictory_or_unverifiable_filters_have_no_route(self):
        either = 'card.id == "D056" || card.id == "D114"'
        for predicate in (
            'card.id == "D056" && card.id == "D114"',
            f'{either} && card.id != "D056"',
            f'card.id != "D056" && ({either})',
            'card.id == "D056" || card.id != "D114"',
            '''card.id.starts_with('C') || card.id == "D056"''',
            'card.id == "D056" || eligible(card)',
            'eligible(card.id == "D056" || card.id == "D114")',
            'card.id == "D056" ||',
            'card.id == "D056") || (card.id == "D114"',
            '(card.id == "D056" || card.id == "D114"',
            'card.id == "D056" || card.id == "D114")',
            'card.id == "D056||D114"',
            'card.id == "NOT_A_CARD" || card.id == "D114"',
            r'card.id != "D05\u{36}"',
        ):
            with self.subTest(predicate=predicate):
                self.assertEqual(self.routes(predicate), [])
        self.assertEqual(self.routes(either, ".take(1)"), [])
        pre_filter_source = """\
pub fn verified_band_d_cards() -> Vec<CardDefinition> {
    vec![]
        .into_iter()
        .chain(
            crate::cards::all_per_card_definitions()
                .into_iter()
                .skip(1)
                .filter(|card| card.id == "D056" || card.id == "D114"),
        )
        .collect()
}
"""
        self.assertEqual(registered_per_card_routes({"src/cards/band_d.rs": pre_filter_source}, {"verified_band_d_cards"}), [])
        for repeated in ('card.id == "D056" && card.id == "D056"', 'card.id == "D056" || card.id == "D056"'):
            with self.subTest(repeated=repeated):
                route, = self.routes(repeated)
                self.assertEqual(route.required_ids, frozenset({"D056"}))
        contradictory_route, = self.routes('card.id == "D056" && card.id != "D056"')
        self.assertFalse(contradictory_route.covers("D056"))
        self.assertFalse(contradictory_route.covers("D055"))


class ReachabilityRepositoryTest(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sources, tests = collect_tree(ROOT)
        cls.ledger = load_ledger(ROOT / "data" / "bga-card-base-ledger.csv")
        cls.report = scan(_production(sources), tests, cls.ledger)

    def test_every_ledger_id_is_classified(self):
        self.assertLessEqual(set(self.ledger), set(self.report["ids"]))
        states = {entry["state"] for entry in self.report["ids"].values()}
        self.assertLessEqual(states, {"defined", "orphan_definition", "reference_only"})

    def test_per_card_definitions_reach_only_their_own_band(self):
        definitions, _ = index_cards(collect_sources())
        for card_id, band in (
            ("D056", "d"), ("D114", "d"), ("C010", "c"), ("A010", "a"), ("B138", "a"),
        ):
            with self.subTest(card_id=card_id):
                self.assertEqual(self.report["ids"][card_id]["state"], "defined")
                rows = [row for row in definitions if row["card_id"] == card_id]
                self.assertEqual(len(rows), 1)
                self.assertEqual(rows[0]["registered_pools"], [f"verified_band_{band}_cards"])
                self.assertTrue(rows[0]["implemented"])

    def test_known_conflicts_only(self):
        known = load_known()
        self.assertEqual(unknown_conflicts(self.report, known), {})
        self.assertLessEqual(set(self.report["conflicts"]), known)

    def test_defined_is_a_strict_subset_of_all_ids(self):
        counts = self.report["counts"]
        self.assertEqual(
            counts["defined"] + counts["orphan_definition"] + counts["reference_only"],
            counts["total_ids"],
        )
        self.assertGreater(counts["defined"], 0)

    def test_out_of_line_test_fixtures_do_not_pollute_ids(self):
        # Synthetic IDs only present in out-of-line #[cfg(test)] files (e.g. A169 in src/registry/tests.rs)
        # must not leak into production reachability IDs.
        self.assertNotIn("A169", self.report["ids"])
        self.assertEqual(set(self.report["ids"]), set(self.ledger))


class OutOfLineCfgTestAuditTest(unittest.TestCase):
    def test_excludes_out_of_line_cfg_test_modules_and_submodules(self):
        from scripts.analyze_card_unlocks import find_out_of_line_cfg_test_paths

        files = {
            "src/lib.rs": (
                "pub mod web;\n"
                "pub mod cards;\n"
                "pub mod helper;\n"
                "// #[cfg(test)] mod cards;\n"
                'const NOTE: &str = "#[cfg(test)] mod web;";\n'
                'const SAMPLES: &[&str] = &["#![cfg(test)]", "#[cfg(test)] mod helper;"];\n'
                'const RAW_BYTES: &[u8] = br#" " #[cfg(test)] mod helper; " "#;\n'
                '#[doc = "Example: #![cfg(test)]"]\n'
                "pub fn documented() {}\n"
            ),
            "src/helper.rs": 'pub const HELPER: &str = "A002";\n',
            "src/web.rs": (
                "pub mod helper;\n"
                "pub fn live() {}\n"
                "#[cfg(test)]\n"
                "mod tests;\n"
                '#[path = "custom_helper.rs"]\n'
                "#[cfg(test)]\n"
                "mod custom;\n"
                "#[cfg(all(feature = \"extra\", test))]\n"
                "mod all_order_tests;\n"
                "#[cfg(all(test, not(target_arch = \"wasm32\")))]\n"
                '#[doc = "tests for [A001]"]\n'
                "mod nested_cfg_tests;\n"
                "#[cfg(not(test))]\n"
                "mod prod_only;\n"
                "#[cfg_attr(test, allow(dead_code))]\n"
                "mod prod_with_cfg_attr;\n"
                "#[cfg(test)]\n"
                "mod inline_suite {\n"
                "    mod inline_child;\n"
                '    include!("included_test_cases.rs");\n'
                "}\n"
                "mod sub {\n"
                "    #[cfg(test)]\n"
                "    mod helper;\n"
                "}\n"
            ),
            "src/web/helper.rs": 'pub const WEB_PROD_HELPER: &str = "A003";\n',
            "src/web/prod_only.rs": 'pub const PROD_ONLY: &str = "A004";\n',
            "src/web/prod_with_cfg_attr.rs": 'pub const CFG_ATTR_PROD: &str = "A005";\n',
            "src/web/tests.rs": (
                "mod nested_helper;\n"
                'const FAKE: &str = "A169";\n'
            ),
            "src/web/tests/nested_helper.rs": 'const NESTED: &str = "E999";\n',
            # Rust Reference: #[path = "custom_helper.rs"] in src/web.rs resolves to src/custom_helper.rs
            "src/custom_helper.rs": 'const CUSTOM: &str = "D999";\n',
            "src/web/custom_helper.rs": 'pub const UNRELATED_PROD: &str = "A006";\n',
            "src/web/all_order_tests.rs": 'const ALL_ORDER: &str = "E998";\n',
            "src/web/nested_cfg_tests.rs": 'const NESTED_CFG: &str = "E997";\n',
            "src/web/inline_suite/inline_child.rs": 'const INLINE_CHILD: &str = "E996";\n',
            "src/included_test_cases.rs": 'const INCLUDED: &str = "E995";\n',
            "src/web/sub/helper.rs": 'const SUB_TEST_HELPER: &str = "E994";\n',
            "src/cards/mod.rs": "pub mod real;\n#[cfg(test)]\nmod band_tests;\n",
            "src/cards/real.rs": 'pub const REAL: &str = "A001";\n',
            "src/cards/band_tests.rs": 'const TEST_ONLY: &str = "E070";\n',
            "src/inner_only_test.rs": '#![cfg(test)]\nconst INNER: &str = "E168";\n',
        }
        excluded = find_out_of_line_cfg_test_paths(files)
        self.assertEqual(
            excluded,
            {
                "src/web/tests.rs",
                "src/web/tests/nested_helper.rs",
                "src/custom_helper.rs",
                "src/web/all_order_tests.rs",
                "src/web/nested_cfg_tests.rs",
                "src/web/inline_suite/inline_child.rs",
                "src/included_test_cases.rs",
                "src/web/sub/helper.rs",
                "src/cards/band_tests.rs",
                "src/inner_only_test.rs",
            },
        )
        # Ensure none of the production files were falsely excluded
        for prod_file in (
            "src/lib.rs",
            "src/helper.rs",
            "src/web.rs",
            "src/web/helper.rs",
            "src/web/prod_only.rs",
            "src/web/prod_with_cfg_attr.rs",
            "src/web/custom_helper.rs",
            "src/cards/real.rs",
        ):
            self.assertNotIn(prod_file, excluded)

        prod = _production(files)
        self.assertEqual(prod["src/web/tests.rs"], "")
        self.assertEqual(prod["src/included_test_cases.rs"], "")
        self.assertIn("A001", prod["src/cards/real.rs"])
        self.assertIn("A003", prod["src/web/helper.rs"])

    def test_escaping_parent_path_does_not_exclude_unrelated_root_file(self):
        from scripts.analyze_card_unlocks import find_out_of_line_cfg_test_paths

        files = {
            "band_e.rs": '#[cfg(test)]\n#[path = "../tests.rs"]\nmod ext;\n',
            "tests.rs": 'pub const UNRELATED: &str = "A001";\n',
        }
        self.assertEqual(find_out_of_line_cfg_test_paths(files), set())

    def test_consistency_source_index_excludes_test_only_defs_but_keeps_owning_tests(self):
        from scripts.check_bga_card_status_consistency import SourceIndex

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            src = root / "src"
            tests = root / "tests"
            (src / "web").mkdir(parents=True)
            tests.mkdir(parents=True)
            (src / "lib.rs").write_text("pub mod web;\n", encoding="utf-8")
            (src / "web.rs").write_text(
                'pub fn live() { let _ = "A001"; }\n#[cfg(test)]\nmod tests;\n',
                encoding="utf-8",
            )
            (src / "web" / "tests.rs").write_text(
                '#[test]\nfn a001_web_case() { let _ = ("A001", "E070"); }\n',
                encoding="utf-8",
            )
            (tests / "a001_integration.rs").write_text(
                '#[test]\nfn a001_int_case() {}\n',
                encoding="utf-8",
            )
            idx = SourceIndex(src=src, integration=tests)
            self.assertIn("A001", idx.defined)
            self.assertNotIn("E070", idx.defined)
            self.assertEqual(len(idx.defined["A001"]), 1)
            self.assertTrue(idx.defined["A001"][0].endswith("src/web.rs"))
            self.assertEqual(len(idx.tested["A001"]), 3)


class DirectPerCardRouteTest(unittest.TestCase):
    def routes_for(self, call):
        return self.routes_for_body(f"    vec![\n        {call},\n    ]")

    def routes_for_body(self, body):
        source = (
            "pub fn verified_build_stable_cards() -> Vec<CardDefinition> {\n"
            f"{body}\n"
            "}\n"
        )
        production = {
            "src/cards/presets.rs": source,
            "src/cards/per_card/a001.rs": "pub fn per_card_a001() {}\n",
        }
        return registered_direct_per_card_routes(
            production, {"verified_build_stable_cards"}
        )

    def test_direct_call_registers_the_card_in_the_seed_pool(self):
        routes = self.routes_for("crate::cards::per_card_generated::a001::card_definition()")
        self.assertEqual(len(routes), 1)
        route, = routes
        self.assertEqual(route.pool, "verified_build_stable_cards")
        self.assertTrue(route.covers("A001"))
        self.assertFalse(route.covers("A002"))

    def test_discarded_and_nested_calls_do_not_register(self):
        call = "crate::cards::per_card_generated::a001::card_definition()"
        for body in (
            f"    let _ = {call};\n    vec![]",
            f"    let _ = vec![{call}];\n    vec![]",
            f"    vec![{call}];\n    vec![other()]",
            f"    vec![wrapper(other(), {call})]",
            f"    vec![{{ let _ = {call}; other() }}]",
            f"    vec![{call}].into_iter().take(0).collect()",
            f"    vec![{call}; 0]",
        ):
            with self.subTest(body=body):
                self.assertEqual(self.routes_for_body(body), [])

    def test_only_returned_elements_count_after_setup(self):
        call = "crate::cards::per_card_generated::a001::card_definition()"
        routes = self.routes_for_body(
            f"    let minor = CardKind::MinorImprovement;\n"
            f"    vec![other(minor, vec![1, 2]), {call},]"
        )
        self.assertEqual(len(routes), 1)
        self.assertTrue(routes[0].covers("A001"))

    def test_direct_call_to_unknown_module_is_ignored(self):
        routes = self.routes_for("crate::cards::per_card_generated::z999::card_definition()")
        self.assertEqual(routes, [])

    def test_seed_function_must_be_registered(self):
        source = (
            "pub fn verified_build_stable_cards() -> Vec<CardDefinition> {\n"
            "    vec![\n"
            "        crate::cards::per_card_generated::a001::card_definition(),\n"
            "    ]\n"
            "}\n"
        )
        production = {
            "src/cards/presets.rs": source,
            "src/cards/per_card/a001.rs": "pub fn per_card_a001() {}\n",
        }
        self.assertEqual(
            registered_direct_per_card_routes(production, set()), []
        )


if __name__ == "__main__":
    unittest.main()
