"""Guard the ledger x Rust-code diff (Issue #115 / M10-DATA).

The report talks about the *real* `src/cards` tree, so most tests run against
it: they fail if the ledger and the code stop agreeing on card ids or on which
cards are declared implemented. The parser tests use small synthetic sources so
a formatting change in a card file shows up here as a parser bug, not as a
silent drop from the report.
"""
from __future__ import annotations

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
import json
from pathlib import Path
import subprocess
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

from scripts.card_impl_diff import (
    DEFAULT_JSON,
    DEFAULT_MARKDOWN,
    IMPLEMENTED_REFERENCES,
    UNIMPLEMENTED,
    ParseError,
    SourceIndex,
    build_report,
    collect_per_card_sources,
    compare_cards,
    index_cards,
    main,
    spec_cost,
    parse_cost,
    parse_points,
    render_markdown,
    stratified_ids,
    table_literals,
    variant_family,
)

ROOT = Path(__file__).resolve().parent.parent
_SHARED_REPORT = None


def shared_report() -> dict:
    global _SHARED_REPORT
    if _SHARED_REPORT is None:
        _SHARED_REPORT = build_report(sample_size=16)
    return _SHARED_REPORT


def fixtures(preliminary: dict, audit: dict, base: dict | None = None, specs: dict | None = None):
    return {
        "preliminary": preliminary,
        "audit": audit,
        "base": base or {},
        "specs": specs or {},
    }


def preliminary_row(reference=UNIMPLEMENTED, card_type="小進歩", name_en="Shelter"):
    return {
        "card_id": "A001",
        "card_type": card_type,
        "name_ja": "雨除け",
        "name_en": name_en,
        "implementation_reference": reference,
    }


def audit_row(**overrides):
    row = {
        "card_id": "A001",
        "card_type_normalized": "minor_improvement",
        "review_status": "unverified",
        "eligible_at_2": "unverified",
        "eligible_at_3": "unverified",
        "eligible_at_4": "unverified",
    }
    row.update(overrides)
    return row


def definition(**overrides):
    card = {
        "card_id": "A001",
        "file": "src/cards/band_a.rs",
        "offset": 0,
        "line": 1,
        "helper": None,
        "kind": "minor_improvement",
        "cost": [],
        "points": 0,
        "variants": ["OnPlayGain"],
        "effects_state": "resolved",
        "player_window": None,
        "requirements": [],
        "animal_requirements": [],
        "effects_text": "CardEffect::OnPlayGain { .. }",
        "enclosing_functions": ["verified_band_a_cards"],
        "registered_pools": ["verified_band_a_cards"],
        "implemented": True,
    }
    card.update(overrides)
    return card


class RealTreeTests(unittest.TestCase):
    """The committed ledger and the committed card files must agree on ids."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.report = shared_report()

    def test_every_code_card_is_in_the_ledger(self):
        self.assertEqual(self.report["consistency"]["code_ids_not_in_ledger"], [])
        self.assertTrue(self.report["consistency"]["ok"])

    def test_the_ledger_declaration_matches_the_code(self):
        self.assertEqual(
            self.report["consistency"]["declared_but_missing_in_code"], []
        )

    def test_the_report_is_not_a_verification(self):
        # The report must never promote anything: every row stays unverified,
        # whatever the code and the spec say about the card.
        for card in self.report["cards"]:
            self.assertEqual(card["review_status"], "unverified")
        self.assertNotIn("verified", json.dumps(self.report["counts"]))
        self.assertTrue(
            all(card["declared"] in IMPLEMENTED_REFERENCES or "未実装" in card["declared"]
                for card in self.report["cards"])
        )

    def test_basic_preset_only_is_not_default_registration(self):
        consistency = self.report["consistency"]
        basic = set(consistency["two_player_ab_only"])
        off = set(consistency["code_ids_not_in_default_registry"])
        self.assertEqual(basic, {"B149"})
        self.assertTrue({"A040", "B030", "B038", "B100"}.isdisjoint(off))
        rows = self.report["cards"]
        self.assertEqual(self.report["counts"]["default_registry_cards"], len(rows) - len(off))
        self.assertEqual({r["card_id"] for r in rows if r["implemented"]} & off, basic)
        self.assertTrue({"A036", "D009", "E033"} <= off - basic)
        self.assertEqual(
            off,
            {row["card_id"] for row in self.report["cards"]
             if "not-in-default-registry" in row["findings"]},
        )
        self.assertIn("旧A/B固定回帰用のみ: B149", render_markdown(self.report))

    def test_animal_holding_constructor_does_not_drop_registered_cards(self):
        rows = {row["card_id"]: row for row in self.report["cards"]}
        for key in ("A148", "B012", "B086", "C011", "C012", "D086", "D148", "E011", "E086"):
            with self.subTest(card=key):
                self.assertIn(key, rows)
                self.assertEqual(rows[key]["definitions"], 1)
                self.assertIn("verified_animal_holding_cards", rows[key]["registered_pools"])
                self.assertNotIn("not-in-default-registry", rows[key]["findings"])

    def test_migrated_per_cards_remain_registered(self):
        rows = {row["card_id"]: row for row in self.report["cards"]}
        for card_id, filename in (
            ("A010", "A010.rs"), ("A071", "a071.rs"),
            ("A099", "A099.rs"), ("B014", "B014.rs"),
            ("B138", "b138.rs"),
        ):
            with self.subTest(card=card_id):
                card = rows[card_id]
                self.assertEqual(card["files"], [f"src/cards/per_card/{filename}"])
                self.assertEqual(card["registered_pools"], ["verified_band_a_cards"])
                self.assertTrue(card["implemented"])
                self.assertEqual(card["definitions"], 1)

    def test_discarded_per_card_chain_is_not_default_registration(self):
        with TemporaryDirectory() as directory:
            root = Path(directory)
            (root / "A099.rs").write_text(
                '''pub fn card_definition() -> CardDefinition {
    CardDefinition { id: "A099".to_owned(), kind: CardKind::Occupation,
        cost: vec![], points: 0, effects: vec![] }
}
''',
                encoding="utf-8",
            )
            sources = collect_per_card_sources(root)
        chain = "vec![].into_iter().chain(crate::cards::all_per_card_definitions()).collect()"
        for returned in (True, False):
            with self.subTest(returned=returned):
                body = chain if returned else f"let _discarded = {chain};\n    vec![]"
                sources["src/cards/band_a.rs"] = (
                    "pub fn verified_band_a_cards() -> Vec<CardDefinition> {\n"
                    f"    {body}\n}}\n"
                )
                rows, _ = index_cards(sources)
                card = next(row for row in rows if row["card_id"] == "A099")
                self.assertEqual(card["in_default_registry"], returned)
                self.assertEqual(card["registered_pools"], ["verified_band_a_cards"] if returned else [])

    def test_high_risk_cards_are_located_not_merely_missing(self):
        # D159 (Issue #3729) now has a per-card definition, so it is located
        # in-code instead of ledger-only. The report still has to say where
        # each high-risk card lives, or an absent card looks "clean".
        high_risk = self.report["consistency"]["high_risk_cards"]
        self.assertEqual(high_risk["A005"], "in-code")
        self.assertEqual(high_risk["D159"], "in-code")


class ReportHonestyTests(unittest.TestCase):
    """The distinction between a real gap, vocabulary noise and a parser limit."""

    @classmethod
    def setUpClass(cls) -> None:
        cls.report = shared_report()

    def test_every_finding_is_classified_exactly_once(self):
        for card in self.report["cards"]:
            classes = card["finding_class"]
            self.assertEqual(
                sorted(["hard", "informational", "parser_gap"]),
                sorted(classes),
                card["card_id"],
            )
            combined = classes["hard"] + classes["informational"] + classes["parser_gap"]
            self.assertEqual(sorted(combined), sorted(card["findings"]), card["card_id"])

    def test_the_three_buckets_partition_the_cards_with_findings(self):
        counts = self.report["counts"]
        self.assertEqual(
            counts["cards_with_hard_findings"]
            + counts["cards_with_informational_findings_only"]
            + counts["cards_with_parser_gap_only"],
            counts["cards_with_findings"],
        )

    def test_vocabulary_only_findings_are_not_called_hard(self):
        for card in self.report["cards"]:
            if card["finding_class"]["hard"]:
                continue
            self.assertNotIn(
                "effect-hook-unresolved-in-code", card["finding_class"]["hard"]
            )

    def test_the_hard_findings_are_the_reviewed_ones(self):
        # Pinned: changing this list means re-reading each card in `src/cards`.
        # Each entry was confirmed against the source, not inferred from the diff.
        # Updated after V05/V10 spec port (PR #1230) which revealed new cost/points diffs.
        # Updated 2026-12: A005 spec now records cost/points (PR #1222), so it no longer has hard findings.
        # Updated 2026-12-18 (#2128/#2129): D043 now carries its printed point
        # in band_d.rs, D056 ships `vec![]` on purpose (effect wired in
        # d_round_and_cooking_ops.rs), and D082's animal payment has no goods
        # equivalent, so all three moved to informational findings.
        # Updated 2026-12-26 (#3600): E062 発酵生地 now has a per-card definition
        # whose only code hooks are its two printed prerequisites, while the spec
        # records a before_worker_placement effect. That gap is deliberate and
        # fail-closed (V01/V02/V05 in data/bga-card-specs/E062.json), so E062 joins
        # the reviewed list instead of being quietly dropped.
        # Updated 2026-12-26 (#3739): E164 山の耕作者 now has a per-card
        # definition wired through the field-gain settlement (plow-only sheep
        # grant in field_sow_occ_ops.rs), while the spec records its effect in
        # the after_field_gained vocabulary plus the unresolved V01
        # after_field_plowed trigger, which the code does not model as a
        # CardEffect. That gap is deliberate and fail-closed
        # (data/bga-card-specs/E164.json), so E164 joins the reviewed list.
        # Updated 2026-12-26 (#3364): E053 ボアスピア now has a per-card definition
        # wired through engine hooks (boar-gain counter + FinishPlacement offer),
        # while the spec records its effect in the AfterGoodGain vocabulary, which
        # the code does not model as a CardEffect. That gap is deliberate and
        # fail-closed (V01/V02 in data/bga-card-specs/E053.json), so E053 joins
        # the reviewed list instead of being quietly dropped.
        # Updated 2026-12-26 (#3365): C071 Slurry ships `vec![]` on purpose (effect wired in
        # the harvest breeding-phase offer), while the spec records it in the
        # harvest_breeding_phase / animal_types_bred_at_least vocabulary, which the
        # code does not model as a CardEffect. That gap is deliberate and fail-closed
        # in data/bga-card-specs/C071.json, so C071 joins the reviewed list.
        # Updated 2026-12-26 (#3606): A094 怠惰な種まき ships `effects: vec![]`
        # on purpose — the declined-Sow trigger and the follow-up placement are
        # wired by played-card id in src/engine.rs / src/engine/work.rs, not as a
        # CardEffect — while the spec records a sow_action_declined effect. That
        # gap is deliberate and fail-closed in data/bga-card-specs/A094.json, so
        # A094 joins the reviewed list.
        # Updated 2026-12-26 (#3461): B023 最終章 now has a per-card definition
        # whose only code hook is its printed play prerequisite (rounds 1-13), while the
        # spec records a round-14 early-reveal effect (reveal_round_space_early, operation:
        # other) that has no engine vocabulary yet. That gap is deliberate and
        # fail-closed in data/bga-card-specs/B023.json, so B023 joins the reviewed list.
        hard = {
            card["card_id"]: card["finding_class"]["hard"]
            for card in self.report["cards"]
            if card["finding_class"]["hard"]
        }
        self.assertEqual(
            sorted(hard),
            [
                # A037 left this list in #2732: its optional renovation exchange is now wired.
                "A094",  # A094 (#3606): engine-wired by id, not as a CardEffect.
                # A130 left this list when the 2nd-person space reuse became a
                # CardEffect::Passive (PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound).
                # B055 left this list in #4149 when its cost and prerequisite were
                # aligned with the printed card (free cost, two occupations).
                # B048 left this list when its printed points, prerequisite and
                # OR cost (PlayCost 2 wood / 1 stone) matched the spec.
                "B023", "B072", "C071", "C075", "C117", "C120",
                # C137 炭焼き (#3335): the spec records an after_improvement
                # reaction, but the card ships with `effects: vec![]` because
                # the reaction cannot be expressed in the CardEffect
                # vocabulary; it is wired card-specifically in
                # src/card_events (charcoal-burner hooks).
                "C137",
                # D053 茶屋 (#3982): the spec records the anytime skip-second-
                # placement effect, while the implementation is wired by
                # played-card id in src/engine/anytime.rs and src/engine/work.rs
                # rather than as a CardEffect. This is deliberate and covered
                # by the D053 scenario tests.
                "D053",
                # D129 材木の名手 (#3527): the accepted spec records the
                # harvest_start discard-down-to-5 build choice effect, while
                # the implementation is wired by played-card id through the
                # harvest window in src/harvest.rs and
                # src/harvest_window_and_adjacency.rs rather than as a
                # CardEffect. The definition only carries its 3+ player
                # prerequisite.
                "D129",
                # D130 日曜大工 (#3727): the accepted spec records the
                # after_work_phase Build Rooms effect, while the implementation
                # is wired by played-card id through src/cards/per_card/d130.rs
                # and the work-phase-end dispatch rather than as a CardEffect.
                "D130",
                # E069 スイカ畑 / E070 輪作畑 (#4316): both now have per-card
                # definitions whose only CardEffect is the printed
                # prerequisite, while the spec records the played card's
                # virtual field and the optional last-good follow-up
                # (plow_field / re-sow). Those hooks are wired by played-card
                # id in card_zones::play_from_hand_in_round and the harvest
                # field phase (FeedingPlan::e069_plow_field / e070_resow)
                # because the CardEffect vocabulary cannot express them yet;
                # the gap is deliberate and fail-closed, and the card-field,
                # harvest and Web scenario tests cover both cards.
                "E021", "E031", "E038", "E052", "E053", "E056", "E062", "E069", "E070",
                "E164",
            ],
        )
        self.assertNotIn("D020", hard)  # cost/points match spec; only informational finding.
        self.assertNotIn("D043", hard)  # printed point fixed (#2128).
        self.assertNotIn("D056", hard)  # engine-wired, not a missing effect.
        self.assertNotIn("C053", hard)  # engine-wired batch bonus, not a missing effect.
        self.assertNotIn("C051", hard)  # Issue #3718: toll/refill wired in engine, ENGINE_WIRED_EFFECTS.
        self.assertNotIn("D082", hard)  # animal payment, not comparable as goods.
        self.assertIn("kind-differs-from-spec", hard["C117"])
        self.assertNotIn("B021", hard)  # Printed wood cost fixed in PR #2621.
        # Counter cards B048 and B055 no longer differ from the spec.
        self.assertNotIn("B048", hard)
        self.assertNotIn("B055", hard)
        self.assertIn("cost-differs-from-spec", hard["C075"])
        self.assertIn("cost-differs-from-spec", hard["C120"])
        self.assertIn("cost-differs-from-spec", hard["E021"])
        self.assertIn("cost-differs-from-spec", hard["E031"])
        self.assertIn("points-differ-from-spec", hard["E038"])
        self.assertNotIn("E051", hard)  # Printed wood cost now matches the compiled card.
        self.assertIn("cost-differs-from-spec", hard["E052"])
        self.assertIn("points-differ-from-spec", hard["E052"])
        self.assertIn("cost-differs-from-spec", hard["E056"])
        self.assertIn("points-differ-from-spec", hard["E056"])
        # E062's prerequisite-only hooks are the reviewed V01/V02/V05 gap, not a
        # cost/points disagreement: kind, cost and points all match the spec.
        self.assertIn("effect-hook-unresolved-in-code", hard["E062"])
        self.assertEqual(["effect-hook-unresolved-in-code"], hard["E062"])
        self.assertNotIn("cost-differs-from-spec", hard["E062"])
        self.assertNotIn("points-differ-from-spec", hard["E062"])
        # B023's prerequisite-only hooks are the reviewed unwired round-14 reveal gap,
        # not a cost/points disagreement: kind, cost and points all match the spec.
        self.assertIn("effect-hook-unresolved-in-code", hard["B023"])
        self.assertEqual(["effect-hook-unresolved-in-code"], hard["B023"])
        self.assertNotIn("cost-differs-from-spec", hard["B023"])
        self.assertNotIn("points-differ-from-spec", hard["B023"])
        # E053's boar-conversion trigger is implemented through engine hooks
        # (boar-gain counter + FinishPlacement offer), not a CardEffect, so the
        # spec's after_good_gain is the reviewed V01/V02 gap; kind, cost and
        # points all match the spec.
        self.assertIn("effect-hook-unresolved-in-code", hard["E053"])
        self.assertEqual(["effect-hook-unresolved-in-code"], hard["E053"])
        self.assertNotIn("cost-differs-from-spec", hard["E053"])
        self.assertNotIn("points-differ-from-spec", hard["E053"])

    def test_a_card_with_no_effect_in_code_is_a_hard_gap(self):
        rows = {card["card_id"]: card for card in self.report["cards"]}
        self.assertNotIn("A037", {c["card_id"] for c in self.report["cards"] if c["finding_class"]["hard"]})
        self.assertEqual(rows["E062"]["finding_class"]["hard"], ["effect-hook-unresolved-in-code"])

    def test_unparseable_effects_are_declared_as_a_parser_limit(self):
        # B121 builds its effects in a `let mut` vector the parser does not
        # model. The report must say so instead of calling the card effect-less.
        rows = {card["card_id"]: card for card in self.report["cards"]}
        self.assertIn("unresolved", rows["B121"]["effects_state"])
        self.assertEqual(
            rows["B121"]["finding_class"]["parser_gap"],
            ["effect-hook-not-modelled-in-parser"],
        )
        self.assertEqual(rows["B121"]["finding_class"]["hard"], [])

    def test_d009_cost_shape_is_reported_as_a_representation_choice(self):
        rows = {card["card_id"]: card for card in self.report["cards"]}
        self.assertIn("cost-modelled-as-requirement", rows["D009"]["findings"])
        self.assertEqual(rows["D009"]["finding_class"]["hard"], [])

    def test_engine_wired_effects_are_not_reported_as_missing(self):
        # D056's definition ships `vec![]` on purpose: its printed effect runs
        # in d_round_and_cooking_ops.rs, which this parser does not read (#2129).
        rows = {card["card_id"]: card for card in self.report["cards"]}
        self.assertEqual(rows["D056"]["effects_state"], ["empty"])
        self.assertEqual(rows["D056"]["finding_class"]["hard"], [])
        self.assertIn(
            "effect-wired-outside-definition",
            rows["D056"]["finding_class"]["informational"],
        )
        # A037 carries a real definition since #2732, so it is no longer hard.
        self.assertEqual(rows["A037"]["finding_class"]["hard"], [])

    def test_d082_animal_payment_is_not_a_cost_mismatch(self):
        # D082's spec cost is `return_or_cook_animal`, which the engine enforces
        # through AnimalPlayCost, not through `Vec<(Good, u32)>` (#2129).
        rows = {card["card_id"]: card for card in self.report["cards"]}
        self.assertNotIn("cost-differs-from-spec", rows["D082"]["findings"])
        self.assertIn("spec-cost-not-comparable", rows["D082"]["findings"])
        self.assertEqual(rows["D082"]["finding_class"]["hard"], [])

    def test_cost_expr_items_without_a_goods_equivalent_are_not_comparable(self):
        from scripts.card_impl_diff import _CostNotComparable

        for kind in ("return_or_cook_animal", "return_improvement", "return_stable"):
            with self.assertRaises(_CostNotComparable, msg=kind):
                spec_cost({"play": {"cost": None, "cost_expr": {
                    "type": "item",
                    "item": {"kind": kind, "animal": "boar", "amount": 1},
                }}})

    def test_the_sample_covers_more_than_one_outcome_class(self):
        sample = self.report["stratified_sample"]
        by_id = {card["card_id"]: card for card in self.report["cards"]}
        classes = {
            (",".join(by_id[card_id]["finding_class"]["hard"]) or "clean")
            for card_id in sample["cards"]
        }
        self.assertGreater(len(classes), 1)
        self.assertIn("clean", classes)
        self.assertTrue(any(by_id[cid]["finding_class"]["hard"] for cid in sample["cards"]))

    def test_markdown_separates_hard_findings_from_noise(self):
        text = render_markdown(self.report)
        self.assertIn("### 3.1 重い差分の全件", text)
        self.assertIn("パーサ限界", text)
        self.assertIn("情報提供", text)
        self.assertIn("D043", text)

    def test_a005_spec_cost_is_now_recorded(self):
        # After the BGA spec update (Lane-C Batch C0), A005 now has its cost
        # recorded in the spec JSON. The diff should no longer report a gap.
        # Also verified by PR #1222 which added the V04 cost/points for A005.
        row = {card["card_id"]: card for card in self.report["cards"]}["A005"]
        self.assertEqual(row["cost_code"], [{"good": "food", "amount": 1}])
        self.assertEqual(row["cost_spec"], [{"good": "food", "amount": 1}])
        self.assertNotIn("spec-cost-unrecorded", row["findings"])
        self.assertNotIn("spec-points-unrecorded", row["findings"])
        self.assertEqual(row["findings"], [])

    def test_a_card_the_preliminary_ledger_misses_is_reported(self):
        undeclared = set(self.report["consistency"]["implemented_but_not_declared"])
        self.assertIn("A001", undeclared)

    def test_player_count_variants_are_flagged_not_dropped(self):
        rows = {card["card_id"]: card for card in self.report["cards"]}
        self.assertIn("player-count-variants", rows["B102"]["findings"])
        self.assertGreater(rows["B102"]["definitions"], 1)

    def test_the_stratified_sample_is_deterministic(self):
        sample = self.report["stratified_sample"]
        self.assertEqual(sample["size"], len(sample["cards"]))
        self.assertEqual(len(set(sample["cards"])), len(sample["cards"]))
        self.assertEqual(
            sorted(set(sample["with_findings"]) | set(sample["without_findings"])),
            sorted(sample["cards"]),
        )
        self.assertEqual(sorted(self.report["stratified_sample"]),
                         sorted(json.loads(json.dumps(sample))))


class GeneratedReportTests(unittest.TestCase):
    @classmethod
    def _run_cli(cls, argv: list[str], *, report: dict | None = None):
        out, err = StringIO(), StringIO()
        if report is None:
            with redirect_stdout(out), redirect_stderr(err):
                code = main(argv)
        else:
            with patch("scripts.card_impl_diff.build_report", return_value=report), redirect_stdout(out), redirect_stderr(err):
                code = main(argv)
        return code, out.getvalue(), err.getvalue()

    @classmethod
    def setUpClass(cls):
        directory = TemporaryDirectory()
        cls.addClassCleanup(directory.cleanup)
        cls.output = Path(directory.name) / "audit"
        cls.json_path = cls.output / "report.json"
        cls.md_path = cls.output / "report.md"
        cls.cli_args = ["--json", str(cls.json_path), "--markdown", str(cls.md_path)]
        cls.cli = [sys.executable, "scripts/card_impl_diff.py", *cls.cli_args]
        subprocess.run(cls.cli, cwd=ROOT, check=True)

    def test_default_paths_are_under_target(self):
        output = ROOT / "target" / "card-audit"
        self.assertEqual(DEFAULT_JSON, output / "card-implementation-diff.json")
        self.assertEqual(DEFAULT_MARKDOWN, output / "card-implementation-diff.md")

    def test_generated_report_matches_the_tree(self):
        generated = json.loads(self.json_path.read_text(encoding="utf-8"))
        self.assertEqual(generated, shared_report())

    def test_generated_markdown_matches_the_json(self):
        report = json.loads(self.json_path.read_text(encoding="utf-8"))
        text = self.md_path.read_text(encoding="utf-8")
        self.assertEqual(text, render_markdown(report))
        self.assertIn("verified` へ昇格させない", text)

    def test_check_reports_passes_on_generated_reports(self):
        code, _, err = self._run_cli(self.cli_args + ["--check-reports"], report=shared_report())
        self.assertEqual(code, 0, err)

    def test_check_reports_does_not_create_missing_directory(self):
        missing = self.output / "missing"
        code, _, err = self._run_cli(
            ["--check-reports", "--json", str(missing / "report.json"),
             "--markdown", str(missing / "report.md")],
            report=shared_report(),
        )
        self.assertEqual(code, 1, err)
        self.assertIn(f"cannot read generated report {missing / 'report.json'}", err)
        self.assertIn(f"cannot read generated report {missing / 'report.md'}", err)
        self.assertFalse(missing.exists())

    def test_check_reports_rejects_each_stale_report_without_overwriting_it(self):
        with TemporaryDirectory() as directory:
            json_path = Path(directory) / "report.json"
            md_path = Path(directory) / "report.md"
            outputs = (json_path, md_path)
            cli = ["--json", str(json_path), "--markdown", str(md_path)]
            fresh = {
                json_path: self.json_path.read_bytes(),
                md_path: self.md_path.read_bytes(),
            }
            for path, content in fresh.items():
                path.write_bytes(content)
            check = cli + ["--check-reports", "--check"]
            code, _, err = self._run_cli(check, report=shared_report())
            self.assertEqual(code, 0, err)

            stale_cases = {}
            modified = json.loads(fresh[json_path])
            modified["counts"]["default_registry_cards"] -= 1
            stale_cases[json_path] = (
                json.dumps(modified, ensure_ascii=False, indent=2) + "\n"
            ).encode()
            counts = json.loads(fresh[json_path])["counts"]
            registered = counts["default_registry_cards"]
            stale_cases[md_path] = fresh[md_path].replace(
                f"| 既定レジストリに登録されたID | {registered} |".encode(),
                f"| 既定レジストリに登録されたID | {registered - 1} |".encode(),
                1,
            )

            for path, stale in stale_cases.items():
                with self.subTest(path=path.name):
                    self.assertNotEqual(stale, fresh[path])
                    path.write_bytes(stale)
                    if path == json_path:
                        result = subprocess.run(
                            [sys.executable, "scripts/card_impl_diff.py", *check],
                            cwd=ROOT,
                            capture_output=True,
                            text=True,
                        )
                        code, err = result.returncode, result.stderr
                    else:
                        code, _, err = self._run_cli(check, report=shared_report())
                    self.assertEqual(code, 1, err)
                    self.assertIn(f"stale generated report: {path}", err)
                    self.assertEqual(path.read_bytes(), stale)
                    for other in outputs:
                        if path != other:
                            self.assertEqual(other.read_bytes(), fresh[other])
                    path.write_bytes(fresh[path])

            md_path.unlink()
            code, _, err = self._run_cli(check, report=shared_report())
            self.assertEqual(code, 1, err)
            self.assertIn(f"cannot read generated report {md_path}", err)
            self.assertFalse(md_path.exists())
            self.assertEqual(json_path.read_bytes(), fresh[json_path])

    def test_check_mode_passes_on_the_real_tree(self):
        result = subprocess.run(
            [sys.executable, "scripts/card_impl_diff.py", "--check", "--stdout"],
            cwd=ROOT,
            capture_output=True,
            text=True,
        )
        self.assertEqual(result.returncode, 0, result.stderr)


class RuntimeReportTests(unittest.TestCase):
    def run_check(self, text, *extra):
        # B149 is implemented only in the basic preset. Missing ledger rows
        # intentionally fail --check independently of registry parity.
        report = compare_cards(
            [definition(), definition(card_id="B149", in_default_registry=False)],
            fixtures({}, {}),
        )
        with TemporaryDirectory() as directory:
            path = Path(directory) / "runtime.json"
            path.write_text(text, encoding="utf-8-sig")
            output = Path(directory) / "reports"
            with (
                patch("scripts.card_impl_diff.build_report", return_value=report),
                redirect_stdout(StringIO()) as stdout,
                redirect_stderr(StringIO()) as stderr,
            ):
                status = main([
                    "--check-runtime-report", str(path),
                    "--json", str(output / "report.json"),
                    "--markdown", str(output / "report.md"), *extra,
                ])
            self.assertFalse(output.exists())
            return status, stdout.getvalue(), stderr.getvalue()

    def test_parity_is_independent_of_ledger_check(self):
        text = '{"defined_card_ids": ["A001"]}'
        status, stdout, stderr = self.run_check(text)
        self.assertEqual(status, 0, stderr)
        self.assertIn("parity: static=1 runtime=1", stdout)
        status, _, stderr = self.run_check(text, "--check")
        self.assertEqual(status, 1)
        self.assertIn("ledger and code disagree", stderr)

    def test_parity_preserves_json_stdout(self):
        status, stdout, stderr = self.run_check('{"defined_card_ids": ["A001"]}', "--stdout")
        self.assertEqual(status, 0, stderr)
        self.assertEqual(json.loads(stdout)["counts"]["default_registry_cards"], 1)
        self.assertIn("parity", stderr)

    def test_reports_both_differences_even_for_equal_counts(self):
        for ids, static_only, runtime_only in (
            ([], ["A001"], []),
            (["A001", "B138"], [], ["B138"]),
            (["B138"], ["A001"], ["B138"]),
        ):
            with self.subTest(ids=ids):
                status, _, stderr = self.run_check(json.dumps({"defined_card_ids": ids}))
                self.assertEqual(status, 1)
                self.assertIn(f"static_only={static_only}", stderr)
                self.assertIn(f"runtime_only={runtime_only}", stderr)

    def test_rejects_invalid_runtime_reports(self):
        for text in (
            "{", "[]", "{}", '{"defined_card_ids": "A001"}',
            '{"defined_card_ids": [1]}', '{"defined_card_ids": ["A1"]}',
            '{"defined_card_ids": ["A001", "A001"]}',
            '{"defined_card_ids": [], "defined_card_ids": ["A001"]}',
        ):
            with self.subTest(text=text):
                status, _, stderr = self.run_check(text)
                self.assertEqual(status, 2)
                self.assertIn("invalid runtime report", stderr)
                self.assertNotIn("Traceback", stderr)


class ParserTests(unittest.TestCase):
    def test_parse_cost_orders_and_lowercases(self):
        self.assertEqual(
            parse_cost("vec![(Good::Wood, 1), (Good::Clay, 2)]"),
            [{"good": "clay", "amount": 2}, {"good": "wood", "amount": 1}],
        )
        self.assertEqual(parse_cost("vec![]"), [])
        self.assertIsNone(parse_cost("Vec::new()"))
        self.assertIsNone(parse_cost(None))

    def test_parse_points_rejects_expressions(self):
        self.assertEqual(parse_points("0"), 0)
        self.assertEqual(parse_points(" -2 "), -2)
        self.assertIsNone(parse_points("card.points"))

    def test_variant_families_map_the_worker_hooks(self):
        self.assertEqual(variant_family("AfterWorkerGain"), "after_worker_space")
        self.assertEqual(variant_family("AfterAnyWorkerGain"), "after_worker_space")
        self.assertEqual(variant_family("EndGameBonus"), "end_scoring")
        self.assertEqual(variant_family("SomeFutureVariant"), "other")

    def test_stratified_ids_round_robin_per_deck(self):
        ids = [f"{deck}{number:03d}" for deck in "ABC" for number in (1, 2, 3)]
        self.assertEqual(stratified_ids(ids, 4), ["A001", "B001", "C001", "A002"])
        self.assertEqual(stratified_ids(ids, 0), [])


class SourceIndexTests(unittest.TestCase):
    def parse(self, code: str, registry: str = "") -> list[dict]:
        index = SourceIndex({"src/cards/synthetic.rs": code})
        definitions = index.definitions()
        return definitions

    def test_id_constants_support_static_lifetime_visibility_and_reject_ambiguous_duplicates(self):
        from scripts.per_card_audit_sources import card_id_constants

        resolved = card_id_constants(
            'pub(crate) const CARD_ID: &\'static str = "B138";\n'
            'pub const OTHER_ID: &str = "A001";\n'
            'const DUP: &str = "C001";\n'
            'const DUP: &str = "C002";\n'
        )
        self.assertEqual(resolved, {"CARD_ID": "B138", "OTHER_ID": "A001"})

    def test_id_constants_are_file_local_and_must_be_used(self):
        code = '''
        const CARD_ID: &str = "B138";
        const UNUSED: &str = "A099";
        fn card_definition() -> CardDefinition {
            CardDefinition { id: CARD_ID.into(), kind: CardKind::Occupation }
        }
        '''
        cards = SourceIndex({
            "first.rs": code,
            "second.rs": code.replace("B138", "D056").replace("into()", "to_owned()"),
            "third.rs": code.replace("CARD_ID", "MY_CARD_3").replace("B138", "A010"),
            "unbound.rs": code.replace('const CARD_ID: &str = "B138";', ""),
        }).definitions()
        self.assertEqual([card["card_id"] for card in cards], ["B138", "D056", "A010"])

    def test_struct_literal_is_read(self):
        code = """
        pub fn pool() -> Vec<CardDefinition> {
            vec![CardDefinition {
                use_limit: None,
                id: "A005".to_owned(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Food, 1)],
                points: 0,
                effects: vec![CardEffect::OnPlayGain { good: Good::Clay, amount: 1 }],
                post_play: PostPlayDestination::PlayedArea,
            }]
        }
        """
        cards = self.parse(code)
        self.assertEqual([card["card_id"] for card in cards], ["A005"])
        self.assertEqual(cards[0]["kind"], "minor_improvement")
        self.assertEqual(cards[0]["cost"], [{"good": "food", "amount": 1}])
        self.assertEqual(cards[0]["variants"], ["OnPlayGain"])
        self.assertEqual(cards[0]["points"], 0)

    def test_multiline_constructor_closures_are_local_to_their_function(self):
        cards = self.parse("""
        pub fn pool() -> Vec<CardDefinition> {
            let local = |id: &str, kind: CardKind,
                         cost: Vec<(Good, u32)>, points: i32| CardDefinition {
                id: id.into(), kind, cost, points,
                effects: vec![CardEffect::AnimalHolding { capacity: 1 }],
            };
            vec![local("C012", CardKind::MinorImprovement, vec![(Good::Clay, 1)], 2)]
        }

        fn unrelated() { local("C099", CardKind::Occupation, vec![], 9); }
        """)
        self.assertEqual([row["card_id"] for row in cards], ["C012"])
        self.assertEqual(cards[0]["kind"], "minor_improvement")
        self.assertEqual(cards[0]["cost"], [{"good": "clay", "amount": 1}])
        self.assertEqual(cards[0]["points"], 2)
        self.assertEqual(cards[0]["variants"], ["AnimalHolding"])

    def test_helper_constructor_is_expanded(self):
        code = """
        pub fn pool() -> Vec<CardDefinition> {
            fn minor(id: &str, cost: Vec<(Good, u32)>) -> CardDefinition {
                CardDefinition {
                    use_limit: None,
                    id: id.into(),
                    kind: CardKind::MinorImprovement,
                    cost,
                    points: 1,
                    effects: vec![CardEffect::OnPlayGain { good: Good::Clay, amount: 2 }],
                    post_play: PostPlayDestination::PlayedArea,
                }
            }
            vec![minor("A099", vec![(Good::Clay, 1)])]
        }
        """
        cards = self.parse(code)
        self.assertEqual(len(cards), 1)
        self.assertEqual(cards[0]["card_id"], "A099")
        self.assertEqual(cards[0]["helper"], "minor")
        self.assertEqual(cards[0]["cost"], [{"good": "clay", "amount": 1}])

    def test_the_same_helper_name_with_two_arities_is_resolved_by_arity(self):
        code = """
        pub fn pool() -> Vec<CardDefinition> {
            fn card(id: &str, kind: CardKind, cost: Vec<(Good, u32)>) -> CardDefinition {
                CardDefinition {
                    use_limit: None,
                    id: id.into(),
                    kind,
                    cost,
                    points: 0,
                    effects: vec![CardEffect::OnPlayGain { good: Good::Clay, amount: 1 }],
                    post_play: PostPlayDestination::PlayedArea,
                }
            }
            fn card(id: &str, kind: CardKind, cost: Vec<(Good, u32)>, points: i32) -> CardDefinition {
                CardDefinition {
                    use_limit: None,
                    id: id.into(),
                    kind,
                    cost,
                    points,
                    effects: vec![CardEffect::EndGameBonus { rule: ScoreBonusRule::PastureArea }],
                    post_play: PostPlayDestination::PlayedArea,
                }
            }
            vec![
                card("A001", CardKind::MinorImprovement, vec![]),
                card("A002", CardKind::Occupation, vec![], 2),
            ]
        }
        """
        cards = {card["card_id"]: card for card in self.parse(code)}
        self.assertEqual(cards["A001"]["points"], 0)
        self.assertEqual(cards["A001"]["variants"], ["OnPlayGain"])
        self.assertEqual(cards["A002"]["points"], 2)
        self.assertEqual(cards["A002"]["kind"], "occupation")
        self.assertEqual(cards["A002"]["variants"], ["EndGameBonus"])

    def test_table_entry_and_match_arms_are_resolved(self):
        code = """
        pub fn new_mechanism_card_definitions(players: usize) -> Vec<CardDefinition> {
            fn def(
                id: &str,
                kind: CardKind,
                cost: Vec<(Good, u32)>,
                points: i32,
                effects: Vec<CardEffect>,
            ) -> CardDefinition {
                CardDefinition {
                    use_limit: None,
                    id: id.to_owned(),
                    kind,
                    cost,
                    points,
                    effects,
                    post_play: PostPlayDestination::PlayedArea,
                }
            }
            let no_2p = |id: &str| players == 2 && matches!(id, "A040");
            [
                ("A040", vec![CardEffect::PlaceClayOnUnusedFarmyard]),
                (
                    "B030",
                    vec![CardEffect::Passive {
                        rule: PassiveRule::PalisadePerimeterFences,
                    }],
                ),
            ]
            .into_iter()
            .filter(|(id, _)| !no_2p(id))
            .map(|(id, effects)| {
                let kind = if matches!(id, "A040") {
                    CardKind::MinorImprovement
                } else {
                    CardKind::Occupation
                };
                let (cost, points): (Vec<(Good, u32)>, i32) = match id {
                    "A040" => (vec![(Good::Wood, 1)], 0),
                    _ => (vec![], 2),
                };
                def(id, kind, cost, points, effects)
            })
            .collect()
        }
        """
        cards = {card["card_id"]: card for card in self.parse(code)}
        self.assertEqual(cards["A040"]["kind"], "minor_improvement")
        self.assertEqual(cards["A040"]["cost"], [{"good": "wood", "amount": 1}])
        self.assertEqual(cards["A040"]["points"], 0)
        self.assertEqual(cards["B030"]["kind"], "occupation")
        self.assertEqual(cards["B030"]["points"], 2)
        self.assertEqual(cards["B030"]["variants"], ["Passive"])

    def test_table_literals_skips_a_file_without_a_table(self):
        self.assertEqual(table_literals("fn f() -> u8 { 1 }"), [])

    def test_an_unresolvable_kind_fails_loudly(self):
        code = """
        pub fn pool() -> Vec<CardDefinition> {
            vec![CardDefinition {
                use_limit: None,
                id: "A001".into(),
                kind: pick_kind(),
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            }]
        }
        """
        with self.assertRaises(ParseError):
            self.parse(code)

    def test_player_window_is_read_from_the_requirement(self):
        code = """
        pub fn pool() -> Vec<CardDefinition> {
            vec![CardDefinition {
                use_limit: None,
                id: "A157".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![
                    CardEffect::Prerequisite { rule: CardRequirement::MinimumPlayers(4) },
                    CardEffect::OnPlayGain { good: Good::Clay, amount: 1 },
                ],
                post_play: PostPlayDestination::PlayedArea,
            }]
        }
        """
        cards = self.parse(code)
        self.assertEqual(cards[0]["player_window"], [4])
        self.assertEqual(cards[0]["requirements"], ["MinimumPlayers"])


class ComparisonTests(unittest.TestCase):
    def test_a_declared_card_missing_from_code_is_a_drift(self):
        report = compare_cards([], fixtures({"A001": preliminary_row(
            "コード内に定義あり（配布対象要照合）")}, {"A001": audit_row()}))
        self.assertEqual(report["consistency"]["declared_but_missing_in_code"], ["A001"])
        self.assertFalse(report["consistency"]["ok"])

    def test_code_outside_the_ledger_is_a_drift(self):
        report = compare_cards(
            [definition()], fixtures({"A001": preliminary_row()}, {})
        )
        self.assertEqual(report["consistency"]["code_ids_not_in_ledger"], ["A001"])
        self.assertFalse(report["consistency"]["ok"])

    def test_cost_and_points_differences_are_reported_not_resolved(self):
        spec = {
            "card_id": "A001",
            "identity": {"kind": "minor_improvement"},
            "bga": {"eligibility": {"2": "yes", "3": "yes", "4": "yes"}},
            "play": {"cost": [{"good": "wood", "amount": 2}], "printed_points": 3},
            "effects": [{"trigger": "on_play"}],
        }
        report = compare_cards(
            [definition(cost=[{"good": "wood", "amount": 1}], points=0)],
            fixtures(
                {"A001": preliminary_row("コード内に定義あり（配布対象要照合）")},
                {"A001": audit_row()},
                specs={"A001": spec},
            ),
        )
        findings = report["cards"][0]["findings"]
        self.assertIn("cost-differs-from-spec", findings)
        self.assertIn("points-differ-from-spec", findings)
        self.assertEqual(report["cards"][0]["cost_code"], [{"good": "wood", "amount": 1}])
        self.assertEqual(report["cards"][0]["cost_spec"], [{"good": "wood", "amount": 2}])

    def test_the_richer_cost_expr_is_read(self):
        # 2026-12: specs also spell the cost as `cost_expr`. An animal cost has
        # no goods equivalent, so it must not be read as an empty cost.
        self.assertEqual(
            spec_cost({"play": {"cost": None, "cost_expr": {
                "type": "item",
                "item": {"kind": "animal", "animal": "sheep", "amount": 2},
            }}}),
            [{"good": "sheep", "amount": 2}],
        )
        self.assertEqual(
            spec_cost({"play": {"cost": None, "cost_expr": {
                "type": "all_of",
                "items": [
                    {"type": "item", "item": {"kind": "good", "good": "wood", "amount": 1}},
                    {"type": "item", "item": {"kind": "good", "good": "reed", "amount": 2}},
                ],
            }}}),
            [{"good": "reed", "amount": 2}, {"good": "wood", "amount": 1}],
        )

    def test_dynamic_family_cost_is_not_compared_as_fixed(self):
        from scripts.card_impl_diff import _CostNotComparable

        with self.assertRaises(_CostNotComparable):
            spec_cost({"play": {"cost": None, "cost_expr": {
                "type": "all_of",
                "items": [
                    {"type": "item", "item": {"kind": "good", "good": good,
                                             "amount": {"source": "family_count"}}}
                    for good in ("clay", "food")
                ],
            }}})

    def test_an_alternative_cost_is_not_compared_as_a_sum(self):
        # `one_of` is a choice, not a total; reading it as a list would make
        # every such card look mispriced.
        from scripts.card_impl_diff import _CostNotComparable

        with self.assertRaises(_CostNotComparable):
            spec_cost({"play": {"cost": None, "cost_expr": {
                "type": "one_of",
                "options": [
                    {"type": "item", "item": {"kind": "good", "good": "food", "amount": 2}},
                    {"type": "item", "item": {"kind": "good", "good": "grain", "amount": 1}},
                ],
            }}})

    def test_a_hook_family_difference_is_reported(self):
        spec = {
            "card_id": "A001",
            "identity": {"kind": "minor_improvement"},
            "bga": {"eligibility": {"2": "yes", "3": "yes", "4": "yes"}},
            "play": {"cost": [], "printed_points": 0},
            "effects": [{"trigger": "round_start"}],
        }
        report = compare_cards(
            [definition(variants=["OnPlayGain"])],
            fixtures(
                {"A001": preliminary_row("コード内に定義あり（配布対象要照合）")},
                {"A001": audit_row()},
                specs={"A001": spec},
            ),
        )
        self.assertIn("effect-hook-differs-from-spec", report["cards"][0]["findings"])

    def test_a_kind_disagreement_across_all_three_sources_is_reported(self):
        spec = {
            "card_id": "A001",
            "identity": {"kind": "occupation"},
            "bga": {"eligibility": {"2": "yes", "3": "yes", "4": "yes"}},
            "play": {"cost": [], "printed_points": 0},
            "effects": None,
        }
        report = compare_cards(
            [definition()],  # code says minor_improvement (A001 fixture)
            fixtures(
                {"A001": preliminary_row("コード内に定義あり（配布対象要照合）")},
                {"A001": audit_row(card_type_normalized="occupation")},
                specs={"A001": spec},
            ),
        )
        findings = report["cards"][0]["findings"]
        self.assertIn("kind-differs-from-audit-ledger", findings)
        self.assertIn("kind-differs-from-spec", findings)
        self.assertEqual(report["cards"][0]["finding_class"]["hard"], findings)

    def test_the_markdown_names_the_findings_and_the_gate(self):
        report = compare_cards(
            [definition(cost=None)],
            fixtures({"A001": preliminary_row()}, {"A001": audit_row()}),
        )
        text = render_markdown(report)
        self.assertIn("`preliminary-says-unimplemented`", text)
        self.assertIn("verified` へ昇格させない", text)
        self.assertIn("A001", text)


if __name__ == "__main__":
    unittest.main()
