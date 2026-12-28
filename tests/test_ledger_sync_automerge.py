"""Contract checks for the optional ledger-sync auto-merge workflow."""
from __future__ import annotations

import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "ledger-sync-automerge.yml"


class LedgerSyncAutoMergeWorkflowTests(unittest.TestCase):
    def setUp(self) -> None:
        self.text = WORKFLOW.read_text(encoding="utf-8")

    def test_triggers_only_on_ledger_sync_branch_ci_completion(self) -> None:
        self.assertIn('head_branch == \'ledger-sync/auto\'', self.text)
        self.assertIn("github.event.workflow_run.conclusion == 'success'", self.text)
        self.assertIn("workflows:", self.text)
        self.assertIn("types: [completed]", self.text)

    def test_merges_only_status_only_paths_and_pins_the_checked_head(self) -> None:
        self.assertIn("data/bga-card-base-ledger", self.text)
        self.assertIn("data/bga-card-specs/[A-E][0-9]{3}\\.json", self.text)
        self.assertIn("--required", self.text)
        self.assertIn("--match-head-commit", self.text)
        self.assertIn("--squash", self.text)

    def test_keeps_fail_closed_when_checks_are_not_green(self) -> None:
        self.assertIn("required checks are not all green", self.text)
        self.assertIn("exit 0", self.text)
        self.assertNotIn("--admin", self.text)


if __name__ == "__main__":
    unittest.main()
