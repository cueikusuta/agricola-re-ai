import io
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import scripts.check_web_decision_types as check


class WebDecisionTypesTest(unittest.TestCase):
    def make_tree(self, web_rs, index_html, paid_plow_rs="", extra_files=None):
        temp = tempfile.TemporaryDirectory()
        root = Path(temp.name)
        (root / "src/web").mkdir(parents=True)
        (root / "web").mkdir()
        (root / "src/web.rs").write_text(web_rs, encoding="utf-8")
        (root / "web/index.html").write_text(index_html, encoding="utf-8")
        if paid_plow_rs:
            (root / "src/web/paid_plow.rs").write_text(paid_plow_rs, encoding="utf-8")
        for rel, content in (extra_files or {}).items():
            path = root / rel
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(content, encoding="utf-8")
        self.addCleanup(temp.cleanup)
        return root

    def test_current_repository_has_no_unhandled_types(self):
        root = Path(__file__).resolve().parents[1]
        self.assertEqual(check.check(root), [])
        self.assertEqual(check.check_pending_payload_types(root), [])

    def test_unhandled_emitted_type_is_reported(self):
        root = self.make_tree(
            'json!({"type": "new_view", "decision_id": 1})',
            'else if(decision.type==="other_view"){}',
        )
        missing = check.check(root)
        self.assertEqual([name for name, _ in missing], ["new_view"])

    def test_unhandled_type_in_decisions_module_is_reported(self):
        root = self.make_tree(
            "", "", extra_files={"src/web/decisions.rs": 'json!({"type":"new_view"})'}
        )
        self.assertEqual(check.check(root), [("new_view", "src/web/decisions.rs:1")])

    def test_client_optional_chain_and_inequality_are_handled(self):
        root = self.make_tree(
            'json!({"type": "new_view"})',
            'if(decision?.type!=="new_view")return;',
        )
        self.assertEqual(check.check(root), [])

    def test_unsupported_fallback_is_ignored(self):
        root = self.make_tree('json!({"type": "unsupported"})', "")
        self.assertEqual(check.check(root), [])

    def test_allowlisted_type_is_ignored(self):
        root = self.make_tree('json!({"type": "allowlisted_view"})', "")
        with mock.patch.dict(check.UNHANDLED_ALLOWLIST, {"allowlisted_view": "test entry"}):
            self.assertEqual(check.check(root), [])

    def test_dynamic_paid_plow_types_are_extracted(self):
        root = self.make_tree(
            "",
            "",
            'let (kind, card, cost) = match self.source {\n'
            '    OwnerPlowSource::SeedAlmanac => ("paid_plow", "E018", 1),\n'
            '    OwnerPlowSource::MolePlow => ("additional_plow", "C020", 0),\n'
            '};',
        )
        missing = [name for name, _ in check.check(root)]
        self.assertEqual(missing, ["additional_plow", "paid_plow"])

    def test_new_pending_payload_type_without_web_reference_is_reported(self):
        root = self.make_tree(
            "",
            'else if(decision.type==="known"){}',
            extra_files={
                "src/card_events/worker.rs": 'let payload = json!({"type": "new_custom_pending"});',
            },
        )
        missing = check.check_pending_payload_types(root)
        self.assertEqual([name for name, _ in missing], ["new_custom_pending"])

    def test_pending_payload_type_referenced_in_web_helper_is_handled(self):
        root = self.make_tree(
            'fn is_offer() { pending.context["type"] == "new_custom_pending" }',
            "",
        )
        self.assertEqual(check.check_pending_payload_types(root), [])

    def test_allowlisted_pending_payload_type_is_ignored(self):
        root = self.make_tree(
            "",
            "",
            extra_files={
                "src/card_events/worker.rs": 'let payload = json!({"type": "d159_reed_seller"});',
            },
        )
        self.assertEqual(check.check_pending_payload_types(root), [])

    def test_pending_payload_type_only_in_helper_is_reported(self):
        root = self.make_tree(
            "",
            "",
            extra_files={
                "src/card_events/worker.rs": 'let payload = json!({"type": "helper_only_pending"});',
                "src/returning_home.rs": 'fn helper() { let _ = "helper_only_pending"; }',
            },
        )
        missing = check.check_pending_payload_types(root)
        self.assertEqual([name for name, _ in missing], ["helper_only_pending"])

    def test_new_custom_op_variant_without_web_reference_is_reported(self):
        root = self.make_tree(
            "",
            "",
            extra_files={
                "src/returning_home.rs": 'pub enum ReturningHomeOp {\n    NewOp {\n        candidate_spaces: Vec<Space>,\n    },\n}\n',
            },
        )
        missing = check.check_custom_op_variants(root)
        self.assertEqual([name for name, _ in missing], ["ReturningHomeOp::NewOp"])

    def test_custom_op_variant_referenced_in_web_layer_is_handled(self):
        root = self.make_tree(
            "fn f() { let _ = ReturningHomeOp::NewOp; }",
            "",
            extra_files={
                "src/returning_home.rs": 'pub enum ReturningHomeOp {\n    NewOp,\n}\n',
            },
        )
        self.assertEqual(check.check_custom_op_variants(root), [])

    def test_current_repository_has_no_unhandled_custom_op_variants(self):
        root = Path(__file__).resolve().parents[1]
        self.assertEqual(check.check_custom_op_variants(root), [])

    def test_current_repository_has_no_unhandled_pending_kind_variants(self):
        root = Path(__file__).resolve().parents[1]
        self.assertEqual(check.check_pending_kind_variants(root), [])

    def test_new_pending_kind_variant_without_web_reference_is_reported(self):
        root = self.make_tree(
            'fn view() { match &pending.kind { PendingKind::Known => {}, } }',
            "",
            extra_files={
                "src/pending.rs": 'pub enum PendingKind {\n    Known,\n    NewVariant {\n        value: u32,\n    },\n}\n',
            },
        )
        missing = check.check_pending_kind_variants(root)
        self.assertEqual([name for name, _ in missing], ["NewVariant"])

    def test_allowlisted_pending_kind_variant_is_ignored(self):
        root = self.make_tree(
            "",
            "",
            extra_files={
                "src/pending.rs": 'pub enum PendingKind {\n    ChoosePayment,\n}\n',
            },
        )
        self.assertEqual(check.check_pending_kind_variants(root), [])


    def test_pending_kind_unit_variant_without_trailing_comma(self):
        root = self.make_tree(
            "",
            "",
            extra_files={"src/pending.rs": "pub enum PendingKind {\n    NewVariant\n}\n"},
        )
        self.assertEqual(
            check.check_pending_kind_variants(root),
            [("NewVariant", "src/pending.rs:2")],
        )

    def test_pending_kind_comments_and_literals_are_not_references(self):
        root = self.make_tree(
            '// PendingKind::NewVariant\n'
            '/* outer /* nested */ PendingKind::NewVariant */\n'
            'let a = "PendingKind::NewVariant";\n'
            'let b = r#"PendingKind::NewVariant"#;\n'
            'match x { PendingKind :: Known => (), }\n',
            "",
            extra_files={
                "src/pending.rs": 'pub enum PendingKind {\n'
                '    // Unmatched comment punctuation ( [ {\n'
                '    #[doc = "raw comment-like punctuation }"]\n'
                '    Known,\n'
                '    NewVariant,\n}\n',
            },
        )
        self.assertEqual(
            check.check_pending_kind_variants(root),
            [("NewVariant", "src/pending.rs:5")],
        )

    def test_pending_kind_missing_or_unbalanced_enum_fails_closed(self):
        for text in [
            "",
            "pub enum Wrong { NewVariant, }",
            "pub enum PendingKind { NewVariant {",
            "pub enum PendingKind { }",
        ]:
            with self.subTest(text=text):
                root = self.make_tree("", "", extra_files={"src/pending.rs": text})
                with self.assertRaises(ValueError):
                    check.check_pending_kind_variants(root)
                self.assertEqual(check.main(["--root", str(root)]), 1)

    def test_pending_kind_multiline_and_nested_variants(self):
        root = self.make_tree(
            "match v { PendingKind::Unit => (), PendingKind::Tuple(..) => (), }",
            "",
            extra_files={
                "src/pending.rs": "pub enum PendingKind {\n"
                "    Unit,\n"
                "    Tuple\n    (Vec<(u8, u8)>),\n"
                "    NewVariant { values: [u8; 2] },\n}\n",
            },
        )
        self.assertEqual(
            check.check_pending_kind_variants(root),
            [("NewVariant", "src/pending.rs:5")],
        )


    def test_custom_op_unit_variant_and_lexical_only_reference(self):
        root = self.make_tree(
            '// ReturningHomeOp::NewOp\n'
            'let _ = "ReturningHomeOp::NewOp";',
            "",
            extra_files={
                "src/returning_home.rs": "pub enum ReturningHomeOp {\n"
                "    // unmatched punctuation: (\n"
                ""
                "    NewOp\n}\n",
            },
        )
        self.assertEqual(
            check.check_custom_op_variants(root),
            [("ReturningHomeOp::NewOp", "src/returning_home.rs:3")],
        )

    def test_missing_custom_op_enum_fails_closed(self):
        root = self.make_tree("", "", extra_files={"src/returning_home.rs": ""})
        with self.assertRaises(ValueError):
            check.check_custom_op_variants(root)

    def test_current_repository_has_no_unclassified_allowlist_overlaps(self):
        root = Path(__file__).resolve().parents[1]
        with mock.patch("sys.stdout", new_callable=io.StringIO):
            self.assertEqual(check.main(["--root", str(root)]), 0)

    def test_apiary_deletion_belongs_to_4106_and_cannot_hide_a_missing_handler(self):
        root = self.make_tree(
            'json!({"type":"apiary_sow"})',
            'if (decision.type === "apiary_sow") {}',
            extra_files={
                "src/pending.rs": "pub enum PendingKind { ChoosePayment }",
                "src/returning_home.rs": "pub enum ReturningHomeOp { Gain }",
                "src/web/helper.rs": "let _ = ReturningHomeOp::Gain;",
            },
        )
        with mock.patch.dict(check.UNHANDLED_ALLOWLIST, {"apiary_sow": "existing unhandled view"}):
            with mock.patch("sys.stdout", new_callable=io.StringIO) as out:
                self.assertEqual(check.main(["--root", str(root)]), 0)
                self.assertIn("#4106", out.getvalue())
            (root / "web/index.html").write_text("", encoding="utf-8")
            self.assertEqual(check.check(root), [("apiary_sow", "src/web.rs:1")])

    def test_partial_kinds_report_remaining_sources_without_masking_lost_references(self):
        root = self.make_tree(
            "match kind { PendingKind::BuildStable => {}, PendingKind::ChooseAnimalPlacement => {} }",
            "",
            extra_files={
                "src/pending.rs": "pub enum PendingKind { BuildStable, ChooseAnimalPlacement }",
                "src/returning_home.rs": "pub enum ReturningHomeOp { Gain }",
                "src/web/helper.rs": "let _ = ReturningHomeOp::Gain;",
            },
        )
        with mock.patch.dict(check.PENDING_KIND_ALLOWLIST, check.PARTIAL_PENDING_KINDS):
            with mock.patch("sys.stdout", new_callable=io.StringIO) as out:
                self.assertEqual(check.main(["--root", str(root)]), 0)
        self.assertIn("BuildStable: player 0, C089 on-play offer + D016 pre-space;", out.getvalue())
        self.assertIn("A015 and D089 post-work; human seat only", out.getvalue())
        self.assertIn("ChooseAnimalPlacement: player 0, C147 amount=1 only; unresolved: A167", out.getvalue())
        self.assertIn("gameplay reachability not verified", out.getvalue())
        (root / "src/web.rs").write_text("", encoding="utf-8")
        self.assertEqual(
            [name for name, _ in check.check_pending_kind_variants(root)],
            ["BuildStable", "ChooseAnimalPlacement"],
        )

    def test_partial_coverage_does_not_exempt_unrelated_referenced_kinds(self):
        root = self.make_tree(
            "let _ = PendingKind::BuildStable; let _ = PendingKind::ChoosePayment;",
            "",
        )
        with mock.patch.dict(check.PENDING_KIND_ALLOWLIST, check.PARTIAL_PENDING_KINDS):
            self.assertEqual(
                check.referenced_allowlist_entries(root),
                [("PENDING_KIND_ALLOWLIST", "BuildStable"), ("PENDING_KIND_ALLOWLIST", "ChoosePayment")],
            )

    def test_payload_alias_requires_exact_card_and_emitted_type(self):
        for web in (
            'json!({"type":"c138_unrelated_day_laborer_choice"})',
            'json!({"type":"z999_day_laborer_choice"})',
            'json!({"type":"c138_day_laborer_choice_extra"})',
            'let label = "c138_day_laborer_choice";',
        ):
            with self.subTest(web=web):
                root = self.make_tree(
                    web, "", extra_files={"src/worker.rs": 'json!({"type":"day_laborer_choice"})'}
                )
                self.assertEqual(
                    check.check_pending_payload_types(root), [("day_laborer_choice", "src/worker.rs:1")]
                )

    def test_c138_view_references_day_laborer_payload(self):
        root = self.make_tree(
            'json!({"type":"c138_day_laborer_choice"})',
            "",
            extra_files={
                "src/card_events/worker.rs": 'let payload = json!({"type": "day_laborer_choice"});',
            },
        )
        self.assertEqual(check.check_pending_payload_types(root), [])
        self.assertIn("day_laborer_choice", check.referenced_pending_payload_types(root))

    def test_unrelated_longer_decision_type_does_not_satisfy_pending_payload(self):
        root = self.make_tree(
            'json!({"type":"bake_bread_optional_exchange"})',
            "",
            extra_files={
                "src/card_events/worker.rs": 'let payload = json!({"type": "optional_exchange"});',
            },
        )
        missing = check.check_pending_payload_types(root)
        self.assertEqual([name for name, _ in missing], ["optional_exchange"])

    def test_referenced_handled_view_allowlist_entry_is_reported(self):
        root = self.make_tree(
            'json!({"type": "known_view"})',
            'else if(decision.type==="known_view"){}',
        )
        with mock.patch.dict(check.UNHANDLED_ALLOWLIST, {"known_view": "test entry"}):
            self.assertEqual(
                check.referenced_allowlist_entries(root),
                [("UNHANDLED_ALLOWLIST", "known_view")],
            )
        self.assertEqual(check.referenced_allowlist_entries(root), [])

    def test_referenced_pending_payload_allowlist_entry_is_reported(self):
        root = self.make_tree(
            'fn offer() { let _ = "new_custom_pending"; }',
            "",
            extra_files={
                "src/card_events/worker.rs": 'let payload = json!({"type": "new_custom_pending"});',
            },
        )
        with mock.patch.dict(
            check.UNHANDLED_PENDING_ALLOWLIST, {"new_custom_pending": "test entry"}
        ):
            self.assertEqual(
                check.referenced_allowlist_entries(root),
                [("UNHANDLED_PENDING_ALLOWLIST", "new_custom_pending")],
            )

    def test_referenced_pending_kind_allowlist_entry_is_reported(self):
        root = self.make_tree(
            "fn view() { let _ = PendingKind::Known; }",
            "",
            extra_files={"src/pending.rs": "pub enum PendingKind {\n    Known,\n}\n"},
        )
        with mock.patch.dict(check.PENDING_KIND_ALLOWLIST, {"Known": "test entry"}):
            self.assertEqual(
                check.referenced_allowlist_entries(root),
                [("PENDING_KIND_ALLOWLIST", "Known")],
            )

    def test_referenced_returning_home_op_allowlist_entry_is_reported(self):
        root = self.make_tree(
            "fn view() { let _ = ReturningHomeOp::NewOp; }",
            "",
            extra_files={"src/returning_home.rs": "pub enum ReturningHomeOp {\n    NewOp,\n}\n"},
        )
        with mock.patch.dict(check.RETURNING_HOME_OP_ALLOWLIST, {"NewOp": "test entry"}):
            self.assertEqual(
                check.referenced_allowlist_entries(root),
                [("RETURNING_HOME_OP_ALLOWLIST", "NewOp")],
            )

    def test_referenced_allowlist_entry_fails_main(self):
        root = self.make_tree(
            "fn view() {\n"
            "    let _ = PendingKind::Known;\n"
            "    let _ = ReturningHomeOp::Gain;\n"
            '    let _ = "custom_offer";\n'
            "}\n",
            "",
            extra_files={
                "src/pending.rs": "pub enum PendingKind {\n    Known,\n}\n",
                "src/returning_home.rs": "pub enum ReturningHomeOp {\n    Gain,\n}\n",
                "src/card_events/worker.rs": 'let payload = json!({"type": "custom_offer"});',
            },
        )
        self.assertEqual(check.main(["--root", str(root)]), 0)
        with mock.patch.dict(
            check.UNHANDLED_PENDING_ALLOWLIST, {"custom_offer": "test entry"}
        ):
            self.assertEqual(check.main(["--root", str(root)]), 1)


if __name__ == "__main__":
    unittest.main()
