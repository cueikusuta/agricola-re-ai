"""Unit tests for the independent, fail-closed card eligibility ledger."""
import unittest

from scripts.validate_card_catalog import (
    AUDIT_FIELDS,
    review_ledger,
    stratified_audit_sample,
)


def prelim(card_id="A001", card_type="小進歩", english="Shelter"):
    return {
        "card_id": card_id, "deck": card_id[0], "card_type": card_type,
        "name_ja": "雨除け", "name_en": english,
    }


def audit(card_id="A001", **overrides):
    """One audit row with every required column of the current schema."""
    row = {field: "" for field in AUDIT_FIELDS}
    row.update(
        {
            "card_id": card_id, "card_type_normalized": "minor_improvement",
            "eligible_at_2": "unverified", "eligible_at_3": "unverified",
            "eligible_at_4": "unverified", "review_status": "unverified",
            "reference_type": "secondary_catalog",
            "ruleset_version": "2016-revised", "review_origin": "preliminary",
        }
    )
    row.update(overrides)
    return row


def reviewed_row(card_id="A001", **overrides):
    """A row a reviewer worked on, complete enough to be promoted to `verified`."""
    row = audit(
        card_id,
        review_origin="reviewed",
        verification_category="multiplayer_effect",
        literature_resolution="not_applicable",
        source_summary_ja="一次資料の該当箇所を確認したと仮定する記録（テスト fixture）",
    )
    row.update(overrides)
    return row


class CardCatalogAuditTests(unittest.TestCase):
    def test_preliminary_never_counts_as_verified(self):
        result, errors = review_ledger([prelim()], [audit()], require_full=False)
        self.assertEqual(errors, [])
        self.assertFalse(result["verified_4p_card_count_gate"])
        self.assertEqual(result["verified_eligible_by_players"]["4"]["minor_improvement"], 0)

    def test_missing_official_source_is_rejected(self):
            row = audit(review_status="verified", eligible_at_2="yes",
                        eligible_at_3="yes", eligible_at_4="yes")
            _, errors = review_ledger([prelim()], [row], require_full=False)
            self.assertTrue(any("official or wiki reference" in message for message in errors))
            self.assertTrue(any("primary_reference_id" in message for message in errors))

    def test_verified_official_record_counts_eligibility(self):
        row = reviewed_row(review_status="verified", reference_type="official_pdf",
                           primary_reference_id="appendix:A001",
                           primary_reference_url="https://lookout-spiele.de/supported-a001.pdf",
                           source_language="en", reviewed_by="reviewer",
                           reviewed_on="2026-11-06", eligible_at_2="no",
                           eligible_at_3="yes", eligible_at_4="yes")
        result, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertEqual(errors, [])
        self.assertEqual(result["verified_eligible_by_players"]["2"]["minor_improvement"], 0)
        self.assertEqual(result["verified_eligible_by_players"]["4"]["minor_improvement"], 1)

    def test_invalid_verified_metadata_never_counts_as_eligible(self):
        row = audit(
            review_status="verified",
            reference_type="official_print",
            primary_reference_id="printed:A001",
            source_language="en",
            reviewed_on="2026-11-06",
            reviewed_by="",  # Missing reviewer provenance.
            eligible_at_2="yes", eligible_at_3="yes", eligible_at_4="yes",
        )
        report, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(errors)
        self.assertEqual(report["review_status_counts"]["verified"], 1)
        self.assertEqual(report["official_verification_progress"]["verified_with_valid_metadata"], 0)
        self.assertEqual(report["verified_eligible_by_players"]["4"]["minor_improvement"], 0)
        self.assertFalse(report["verified_4p_card_count_gate"])
        self.assertFalse(report["official_verification_progress"]["official_verification_complete"])

    def test_partial_ledger_is_not_complete_even_when_every_row_valid(self):
        row = reviewed_row(
            review_status="verified", reference_type="official_print",
            primary_reference_id="printed:A001", source_language="en",
            reviewed_by="reviewer", reviewed_on="2026-11-06",
            eligible_at_2="yes", eligible_at_3="yes", eligible_at_4="yes",
        )
        report, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertEqual(errors, [])
        self.assertEqual(report["official_verification_progress"]["verified_with_valid_metadata"], 1)
        self.assertFalse(report["official_verification_progress"]["official_verification_complete"])

    def test_duplicate_ids_are_rejected(self):
        _, errors = review_ledger([prelim(), prelim()], [audit()], require_full=False)
        self.assertTrue(any("duplicate ID" in message for message in errors))

    def test_invalid_type_and_eligibility_are_rejected(self):
        row = audit(card_type_normalized="occupation", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(any("normalized type" in message for message in errors))
        self.assertTrue(any("unverified card must not be marked eligible" in message for message in errors))

    def test_missing_audit_record_is_rejected(self):
        _, errors = review_ledger([prelim()], [], require_full=False)
        self.assertTrue(any("missing" in message for message in errors))

    def test_invalid_iso_date_is_rejected(self):
        _, errors = review_ledger(
            [prelim()], [audit(reviewed_on="2026-15-99")], require_full=False
        )
        self.assertTrue(any("ISO date" in message for message in errors))

    def test_reviewed_needs_official_is_not_eligible(self):
        row = audit(review_status="reviewed-needs-official", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(
            any("unconfirmed card must not be marked eligible" in message for message in errors)
        )

    def test_rejected_card_is_not_eligible(self):
        row = audit(review_status="rejected", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(
            any("unconfirmed card must not be marked eligible" in message for message in errors)
        )

    def test_verified_needs_english_name(self):
        row = reviewed_row(
            review_status="verified",
            reference_type="official_print",
            primary_reference_id="printed-card:A001:edition-2016",
            source_language="ja",
            reviewed_by="reviewer",
            reviewed_on="2026-11-06",
            eligible_at_2="yes",
            eligible_at_3="yes",
            eligible_at_4="yes",
        )
        _, errors = review_ledger([prelim(english="")], [row], require_full=False)
        self.assertTrue(any("English name" in message for message in errors))

    def test_structure_and_verification_are_reported_separately(self):
        result, errors = review_ledger([prelim()], [audit()], require_full=False)
        self.assertEqual(errors, [])
        self.assertTrue(result["structure_validation"]["ok"])
        self.assertFalse(
            result["official_verification_progress"]["official_verification_complete"]
        )
        self.assertEqual(result["official_verification_progress"]["unverified"], 1)
        self.assertEqual(result["reference_type_counts"]["secondary_catalog"], 1)
        self.assertFalse(result["g2_target_4p_80_each"])

    def test_high_risk_and_sample_queues_are_work_lists(self):
        result, _ = review_ledger([prelim("A005")], [audit("A005")], require_full=False)
        queue = {entry["card_id"] for entry in result["high_risk_audit_queue"]}
        self.assertIn("A005", queue)
        self.assertIn("A005", result["stratified_audit_sample"])

    def test_stratified_sample_is_deterministic_and_bounded(self):
        rows = []
        for deck in "AB":
            for index in range(1, 5):
                rows.append(
                    audit(
                        f"{deck}{index:03d}",
                        card_type_normalized="minor_improvement",
                    )
                )
        for index in range(5, 9):
            rows.append(audit(f"A{index:03d}", card_type_normalized="occupation"))
        sample = stratified_audit_sample(rows, 3)
        self.assertEqual(len(sample), 3)
        self.assertEqual(sample, stratified_audit_sample(rows, 3))
        self.assertEqual(len(set(sample)), 3)
        self.assertEqual(stratified_audit_sample(rows, 0), [])


class LedgerSchemaExtensionTests(unittest.TestCase):
    """The 2026-11-15 scheme is now part of the ledger, not a design note."""

    def test_a_preliminary_row_is_never_verified(self):
        row = reviewed_row(review_status="verified", reference_type="official_print",
                           primary_reference_id="printed:A001",
                           source_language="en", reviewed_by="reviewer",
                           reviewed_on="2026-11-06", eligible_at_2="yes",
                           eligible_at_3="yes", eligible_at_4="yes",
                           review_origin="preliminary")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(any("preliminary origin" in message for message in errors))

    def test_an_unknown_review_origin_is_rejected(self):
        _, errors = review_ledger(
            [prelim()], [audit(review_origin="borrowed")], require_full=False
        )
        self.assertTrue(any("unknown review_origin" in message for message in errors))

    def test_a_verified_row_needs_a_verification_category(self):
        row = reviewed_row(verification_category="", review_status="verified",
                           reference_type="official_print",
                           primary_reference_id="printed:A001",
                           source_language="en", reviewed_by="reviewer",
                           reviewed_on="2026-11-06", eligible_at_2="yes",
                           eligible_at_3="yes", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(
            any("verified row requires verification_category" in m for m in errors), errors
        )

    def test_complex_and_unresolved_need_literature_resolution(self):
        for category in ("complex", "unresolved"):
            row = audit(
                verification_category=category,
                source_summary_ja="文献の該当箇所を読んだ記録",
            )
            _, errors = review_ledger([prelim()], [row], require_full=False)
            self.assertTrue(
                any(f"{category} requires literature_resolution" in m for m in errors),
                (category, errors),
            )

    def test_unresolved_needs_a_checklist_url_and_stays_unverified(self):
        row = audit(
            verification_category="unresolved",
            literature_resolution="unresolved",
            source_summary_ja="文献でも決まらない論点の記録",
        )
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(any("checklist_issue_url" in m for m in errors), errors)
        row["checklist_issue_url"] = "https://github.com/cueikusuta/agricola-re-ai/issues/319"
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertEqual(errors, [])
        # An unresolved card is a question for a human, so it cannot be
        # promoted to `verified` while the question stands.
        row["review_origin"] = "reviewed"
        row["review_status"] = "verified"
        row["reference_type"] = "official_print"
        row["primary_reference_id"] = "printed-card:A001:edition-2016"
        row["source_language"] = "ja"
        row["reviewed_by"] = "reviewer"
        row["reviewed_on"] = "2026-12-11"
        row["eligible_at_2"] = row["eligible_at_3"] = row["eligible_at_4"] = "yes"
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(
            any("unresolved category cannot be verified" in m for m in errors), errors
        )

    def test_resolved_literature_cannot_stay_unresolved(self):
        row = audit(
            verification_category="unresolved",
            literature_resolution="resolved",
            source_summary_ja="文献で決まったはずの記録",
            checklist_issue_url="https://github.com/cueikusuta/agricola-re-ai/issues/319",
        )
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(
            any("unresolved category cannot be literature_resolution=resolved" in m
                for m in errors)
        )

    def test_a_simple_category_needs_a_summary_and_not_applicable_literature(self):
        row = audit(verification_category="simple", literature_resolution="resolved")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(any("simple category requires source_summary_ja" in m for m in errors))
        self.assertTrue(
            any("simple category must use literature_resolution=not_applicable" in m
                for m in errors)
        )

    def test_an_invalid_checklist_url_is_rejected(self):
        row = audit(
            verification_category="unresolved",
            literature_resolution="unresolved",
            source_summary_ja="文献でも決まらない論点の記録",
            checklist_issue_url="http://example.com/319",
        )
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(any("checklist_issue_url" in m for m in errors), errors)

    def test_a_simple_card_cannot_be_verified_from_secondary_catalog(self):
        row = reviewed_row(verification_category="simple",
                           literature_resolution="not_applicable",
                           review_status="verified",
                           reference_type="secondary_catalog",
                           primary_reference_id="wiki:bga:A001",
                           source_language="ja", reviewed_by="reviewer",
                           reviewed_on="2026-12-11", eligible_at_2="yes",
                           eligible_at_3="yes", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        # A `secondary_catalog` source can never carry `verified`; the generic
        # check fires before the per-category one.
        self.assertTrue(
            any("verified without official or wiki reference" in m for m in errors),
            errors,
        )
        report = review_ledger([prelim()], [row], require_full=False)[0]
        self.assertEqual(report["coverage"]["verified_rows"], 0)

    def test_a_simple_card_may_be_verified_from_wiki_verified(self):
        row = reviewed_row(verification_category="simple",
                           literature_resolution="not_applicable",
                           review_status="verified",
                           reference_type="wiki_verified",
                           primary_reference_id="wiki:bga:A001",
                           primary_reference_url="https://boardgamearena.com/A001",
                           source_language="ja", reviewed_by="reviewer",
                           reviewed_on="2026-12-11", eligible_at_2="yes",
                           eligible_at_3="yes", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertEqual(errors, [])

    def test_an_unresolved_card_can_never_be_verified(self):
        row = reviewed_row(verification_category="unresolved",
                           literature_resolution="unresolved",
                           source_summary_ja="未確定の論点の記録",
                           checklist_issue_url="https://github.com/cueikusuta/agricola-re-ai/issues/319",
                           review_status="verified",
                           reference_type="official_print",
                           primary_reference_id="printed-card:A001:edition-2016",
                           source_language="ja", reviewed_by="reviewer",
                           reviewed_on="2026-12-11", eligible_at_2="yes",
                           eligible_at_3="yes", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(any("cannot be verified" in m for m in errors), errors)

    def test_a_complex_card_may_be_classified_before_it_is_verified(self):
        # Regression: the per-category reference-type rule constrains what can
        # *support* `verified`. It must not reject a row that is still
        # unverified but already classified (the blocker register holds six).
        row = audit(
            verification_category="complex",
            literature_resolution="unresolved",
            source_summary_ja="文献の該当箇所を読んだが決まらない",
            checklist_issue_url="https://github.com/cueikusuta/agricola-re-ai/issues/319",
        )
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertEqual(errors, [])

    def test_a_reviewed_needs_official_row_may_carry_a_category(self):
        # `reviewed-needs-official` exists precisely because the official
        # source is still missing; demanding one would make the state
        # unrepresentable.
        row = reviewed_row(verification_category="multiplayer_effect",
                           literature_resolution="unresolved",
                           source_summary_ja="二次資料で効果を確認、公式未確認",
                           checklist_issue_url="https://github.com/cueikusuta/agricola-re-ai/issues/319",
                           review_status="reviewed-needs-official",
                           reference_type="secondary_catalog")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertEqual(errors, [])

    def test_a_complex_card_cannot_be_verified_from_a_wiki_verified_source(self):
        # Regression: this rule used to be unreachable (nested under an
        # `elif` that never ran for classified rows).
        row = reviewed_row(verification_category="complex",
                           literature_resolution="resolved",
                           review_status="verified",
                           reference_type="wiki_verified",
                           primary_reference_id="wiki:bga:A001",
                           primary_reference_url="https://boardgamearena.com/A001",
                           source_language="ja", reviewed_by="reviewer",
                           reviewed_on="2026-12-11", eligible_at_2="yes",
                           eligible_at_3="yes", eligible_at_4="yes")
        _, errors = review_ledger([prelim()], [row], require_full=False)
        self.assertTrue(
            any("complex category requires official or wiki_literature" in m for m in errors),
            errors,
        )

    def test_structure_and_audit_coverage_are_reported_separately(self):
        entries = [
            prelim("A001"),
            prelim("A002"),
        ]
        rows = [
            audit("A001", review_origin="reviewed",
                  verification_category="unresolved",
                  literature_resolution="unresolved",
                  source_summary_ja="文献の要約",
                  checklist_issue_url="https://github.com/cueikusuta/agricola-re-ai/issues/319"),
            audit("A002"),
        ]
        report, errors = review_ledger(entries, rows, require_full=False)
        self.assertEqual(errors, [])
        coverage = report["coverage"]
        self.assertEqual(coverage["rows"], 2)
        self.assertEqual(coverage["structure_validated"], 2)
        self.assertEqual(coverage["audited_rows"], 1)
        self.assertEqual(coverage["verified_rows"], 0)
        self.assertEqual(coverage["structure_validated_share"], 1.0)
        self.assertEqual(coverage["audited_share"], 0.5)
        self.assertEqual(coverage["verified_share"], 0.0)
        self.assertEqual(report["review_origin_counts"], {"preliminary": 1, "reviewed": 1})


if __name__ == "__main__":
    unittest.main()
