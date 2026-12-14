"""Unit and repository-contract tests for scripts/sync_card_implementation_status.py."""
from __future__ import annotations

import csv
import json
from pathlib import Path
import tempfile
import unittest

from scripts.sync_card_implementation_status import (
    ROOT,
    format_report,
    sync_implementation_status,
)


def _write_minimal_repo(
    root: Path,
    *,
    registry_rs: str,
    cards_mod_rs: str,
    cards_band_rs: str,
    card_events_rs: str,
    ledger_rows: list[dict[str, str]],
    specs: dict[str, dict],
    builder_py: str | None = None,
) -> None:
    (root / "src" / "cards").mkdir(parents=True)
    (root / "data" / "bga-card-specs").mkdir(parents=True)
    (root / "scripts").mkdir(parents=True)

    (root / "src" / "registry.rs").write_text(registry_rs, encoding="utf-8")
    (root / "src" / "cards" / "mod.rs").write_text(cards_mod_rs, encoding="utf-8")
    (root / "src" / "cards" / "band_a.rs").write_text(cards_band_rs, encoding="utf-8")
    (root / "src" / "card_events.rs").write_text(card_events_rs, encoding="utf-8")

    fieldnames = ["card_id", "implementation_status"]
    with (root / "data" / "bga-card-base-ledger.csv").open(
        "w", encoding="utf-8-sig", newline=""
    ) as handle:
        writer = csv.DictWriter(handle, fieldnames=fieldnames, lineterminator="\n")
        writer.writeheader()
        writer.writerows(ledger_rows)

    for card_id, spec in specs.items():
        (root / "data" / "bga-card-specs" / f"{card_id}.json").write_text(
            json.dumps(spec, ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )

    if builder_py is not None:
        (root / "scripts" / "build_bga_card_specs.py").write_text(
            builder_py, encoding="utf-8"
        )


def _spec(card_id: str, impl_status: str = "not_started") -> dict:
    return {
        "schema_version": 1,
        "card_id": card_id,
        "review": {
            "status": "bga_checked",
            "implementation_status": impl_status,
        },
    }


class SyncCardImplementationStatusUnitTest(unittest.TestCase):
    def test_synthetic_extraction_classification_and_idempotency(self) -> None:
        registry_rs = """
pub fn build_default_registry() {
    let _ = crate::cards::registered_cards();
}
"""
        cards_mod_rs = """
pub enum CardEffect {
    #[cfg(test)]
    PendingProbe { x: u32 },
    Prerequisite { rule: u8 },
    PostPlayPassLeft,
    OnPlayGain { amount: u32 },
    AfterWorkerGain { amount: u32 },
    DormantStartRound { amount: u32 },
}

impl CardEffect {
    pub fn public_tag(&self) -> &'static str {
        match self {
            CardEffect::OnPlayGain { .. } => "on_play_gain",
            CardEffect::AfterWorkerGain { .. } => "after_worker_gain",
            CardEffect::DormantStartRound { .. } => "dormant_start_round",
            CardEffect::Prerequisite { .. } => "prerequisite",
            CardEffect::PostPlayPassLeft => "post_play_pass_left",
        }
    }
}
"""
        cards_band_rs = """
// Comment mentioning "A099" must never count as implemented.
/* Block comment mentioning "A098" /* nested "A097" */ must never count. */
pub fn registered_cards() -> Vec<CardDefinition> {
    fn card(id: &str, effects: Vec<CardEffect>) -> CardDefinition {
        CardDefinition { id: id.into(), effects }
    }
    let gain = |n: u32| CardEffect::AfterWorkerGain { amount: n };
    let mut local_vec = vec![gain(1)];
    local_vec.push(gain(2));

    vec![
        // Active normal card
        CardDefinition {
            id: "A001".to_owned(),
            effects: vec![CardEffect::OnPlayGain { amount: 1 }],
        },
        // Active card via local helper + local effect vec
        card("A002", local_vec),
        // Active card already marked tested in spec -> preserve tested
        CardDefinition {
            id: "A003".to_owned(),
            effects: vec![CardEffect::OnPlayGain { amount: 2 }],
        },
        // Active card marked in_progress in spec -> keep in_progress + report undetermined
        CardDefinition {
            id: "A004".to_owned(),
            effects: vec![CardEffect::OnPlayGain { amount: 1 }],
        },
        // Registered card with empty effects -> undetermined
        CardDefinition {
            id: "A005".to_owned(),
            effects: vec![],
        },
        // Registered card with only metadata effects -> undetermined
        CardDefinition {
            id: "A006".to_owned(),
            effects: vec![CardEffect::Prerequisite { rule: 1 }, CardEffect::PostPlayPassLeft],
        },
        // Registered card whose only effect handler is a dormant no-op -> undetermined
        CardDefinition {
            id: "A007".to_owned(),
            effects: vec![CardEffect::DormantStartRound { amount: 1 }],
        },
    ]
}

// Unregistered producer function -> A008 must be flagged undetermined, not synced
pub fn unregistered_cards() -> Vec<CardDefinition> {
    vec![
        CardDefinition {
            id: "A008".to_owned(),
            effects: vec![CardEffect::OnPlayGain { amount: 1 }],
        },
    ]
}

#[cfg(test)]
mod tests {
    pub fn registered_cards_test_only() -> Vec<CardDefinition> {
        vec![CardDefinition {
            id: "A099".to_owned(),
            effects: vec![CardEffect::OnPlayGain { amount: 1 }],
        }]
    }
}
"""
        card_events_rs = """
fn handle_on_play_gain(amount: u32) -> Result<EffectResult, String> {
    let _ = amount + 1;
    Ok(EffectResult::Resolved)
}
fn handle_after_worker_gain(amount: u32) -> Result<EffectResult, String> {
    let _ = amount + 2;
    Ok(EffectResult::Resolved)
}
fn handle_dormant_start_round(_amount: u32) -> Result<EffectResult, String> {
    // Dormant no-op
    Ok(EffectResult::Resolved)
}
fn resolve_phase_scan(effect: &CardEffect) -> Result<EffectResult, String> {
    match effect {
        CardEffect::OnPlayGain { amount } => handle_on_play_gain(*amount),
        CardEffect::AfterWorkerGain { amount } => handle_after_worker_gain(*amount),
        CardEffect::DormantStartRound { amount } => {
            handle_dormant_start_round(*amount)
        }
        _ => Ok(EffectResult::Resolved),
    }
}
"""
        ledger_rows = [
            {"card_id": "A001", "implementation_status": "not_started"},
            {"card_id": "A002", "implementation_status": "not_started"},
            {"card_id": "A003", "implementation_status": "not_started"},
            {"card_id": "A004", "implementation_status": "not_started"},
            {"card_id": "A005", "implementation_status": "not_started"},
            {"card_id": "A006", "implementation_status": "not_started"},
            {"card_id": "A007", "implementation_status": "not_started"},
            {"card_id": "A008", "implementation_status": "not_started"},
            {"card_id": "A099", "implementation_status": "not_started"},
        ]
        specs = {
            "A001": _spec("A001", "not_started"),
            "A002": _spec("A002", "not_started"),
            "A003": _spec("A003", "tested"),
            "A004": _spec("A004", "in_progress"),
            "A005": _spec("A005", "not_started"),
            "A006": _spec("A006", "not_started"),
            "A007": _spec("A007", "not_started"),
            "A008": _spec("A008", "implemented"),
            "A099": _spec("A099", "not_started"),
        }
        builder_py = """
CARDS = {"A001": {}, "A003": {}, "A008": {"implementation_status": "implemented"}}
def build_spec(row):
    entry = CARDS[row["card_id"]]
    return {
        "card_id": row["card_id"],
        "review": {
            "implementation_status": entry.get(
                "implementation_status",
                row.get("implementation_status") or "not_started",
            )
        },
    }
"""
        with tempfile.TemporaryDirectory() as tmp:
            tmp_root = Path(tmp)
            _write_minimal_repo(
                tmp_root,
                registry_rs=registry_rs,
                cards_mod_rs=cards_mod_rs,
                cards_band_rs=cards_band_rs,
                card_events_rs=card_events_rs,
                ledger_rows=ledger_rows,
                specs=specs,
                builder_py=builder_py,
            )

            # First run: updates A001, A002, A003 (ledger->tested), A004 (ledger->in_progress)
            first = sync_implementation_status(tmp_root, check_only=False)
            self.assertEqual(first["builder_mismatches"], [])
            self.assertEqual(first["ledger"]["implemented_total_before"], 0)
            self.assertEqual(first["ledger"]["implemented_total_after"], 3)
            self.assertEqual(first["specs"]["implemented_total_before"], 2)
            self.assertEqual(first["specs"]["implemented_total_after"], 4)

            changed_by_id = {c["card_id"]: c for c in first["changed_cards"]}
            self.assertEqual(set(changed_by_id), {"A001", "A002", "A003", "A004"})
            self.assertEqual(changed_by_id["A001"]["ledger_after"], "implemented")
            self.assertEqual(changed_by_id["A002"]["ledger_after"], "implemented")
            self.assertEqual(changed_by_id["A003"]["ledger_after"], "tested")
            self.assertEqual(changed_by_id["A003"]["spec_after"], "tested")
            self.assertEqual(changed_by_id["A004"]["ledger_after"], "in_progress")
            self.assertEqual(changed_by_id["A004"]["spec_after"], "in_progress")

            undet_by_id = {u["card_id"]: u["reason"] for u in first["undetermined_cards"]}
            self.assertEqual(
                undet_by_id,
                {
                    "A004": "existing_in_progress",
                    "A005": "registered_without_effects",
                    "A006": "registered_without_effects",
                    "A007": "registered_but_dormant_handler",
                    "A008": "defined_but_not_registered",
                },
            )
            # Comment/test-only A099 must stay not_started and never appear in changed/undetermined
            self.assertNotIn("A099", changed_by_id)
            self.assertNotIn("A099", undet_by_id)
            # Unregistered A008 must keep its original statuses untouched
            a008_spec = json.loads(
                (tmp_root / "data/bga-card-specs/A008.json").read_text(encoding="utf-8")
            )
            self.assertEqual(a008_spec["review"]["implementation_status"], "implemented")

            # Report formatting smoke check
            rendered = format_report(first)
            self.assertIn("0 -> 3 implemented+tested", rendered)
            self.assertIn("defined_but_not_registered", rendered)

            # Second run: must be completely idempotent (0 changes, 0 writes)
            second = sync_implementation_status(tmp_root, check_only=False)
            self.assertEqual(second["changed_count"], 0)
            self.assertEqual(second["files_written"], 0)
            self.assertEqual(second["builder_mismatches"], [])

    def test_builder_mismatch_fails_closed_without_writing(self) -> None:
        registry_rs = "pub fn build_default_registry() { let _ = crate::cards::reg(); }\n"
        cards_mod_rs = "pub enum CardEffect { OnPlayGain { amount: u32 } }\n"
        cards_band_rs = """
pub fn reg() -> Vec<CardDefinition> {
    vec![CardDefinition { id: "A001".into(), effects: vec![CardEffect::OnPlayGain { amount: 1 }] }]
}
"""
        card_events_rs = """
fn handle_g(a: u32) -> Result<EffectResult, String> { let _ = a + 1; Ok(EffectResult::Resolved) }
fn run(e: &CardEffect) -> Result<EffectResult, String> {
    match e { CardEffect::OnPlayGain { amount } => handle_g(*amount) }
}
"""
        # Builder hardcodes "not_started", conflicting with synced "implemented"
        builder_py = """
CARDS = {"A001": {"implementation_status": "not_started"}}
def build_spec(row):
    return {"card_id": row["card_id"], "review": {"implementation_status": "not_started"}}
"""
        with tempfile.TemporaryDirectory() as tmp:
            tmp_root = Path(tmp)
            _write_minimal_repo(
                tmp_root,
                registry_rs=registry_rs,
                cards_mod_rs=cards_mod_rs,
                cards_band_rs=cards_band_rs,
                card_events_rs=card_events_rs,
                ledger_rows=[{"card_id": "A001", "implementation_status": "not_started"}],
                specs={"A001": _spec("A001", "not_started")},
                builder_py=builder_py,
            )
            report = sync_implementation_status(tmp_root, check_only=False)
            self.assertEqual(len(report["builder_mismatches"]), 1)
            self.assertEqual(report["files_written"], 0)
            # Spec file must not have been mutated when builder drift was detected
            spec = json.loads(
                (tmp_root / "data/bga-card-specs/A001.json").read_text(encoding="utf-8")
            )
            self.assertEqual(spec["review"]["implementation_status"], "not_started")


class RealRepositorySyncContractTest(unittest.TestCase):
    def test_repo_is_synced_idempotent_and_builder_consistent(self) -> None:
        report = sync_implementation_status(ROOT, check_only=True)
        self.assertEqual(
            report["changed_count"],
            0,
            f"Ledger/specs are out of sync with src/: {report['changed_cards'][:10]}",
        )
        self.assertEqual(report["builder_mismatches"], [])
        self.assertEqual(report["files_written"], 0)

        undet = {u["card_id"]: u["reason"] for u in report["undetermined_cards"]}
        for implemented_id in ("A037", "B128", "C119", "E013"):
            self.assertNotIn(implemented_id, undet)
        self.assertEqual(undet.get("A036"), "defined_but_not_registered")
        self.assertEqual(undet.get("D009"), "defined_but_not_registered")
        for dormant_id in ("A090", "A151", "A152", "B097", "B135", "C064"):
            self.assertEqual(undet.get(dormant_id), "registered_but_dormant_handler")
        # Partial cards must not be auto-promoted out of in_progress
        self.assertEqual(undet.get("C059"), "existing_in_progress")
        self.assertEqual(undet.get("D012"), "existing_in_progress")


if __name__ == "__main__":
    unittest.main()
