"""Contract: pre-merge ledger sync drift check stays report-only during migration."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = (ROOT / ".github" / "workflows" / "card-audits.yml").read_text(encoding="utf-8")
DOC = (ROOT / "docs" / "agents" / "ai-tasks.md").read_text(encoding="utf-8")


class LedgerPremergeReportOnlyTests(unittest.TestCase):
    def test_card_audits_reports_sync_drift_without_failing(self):
        marker = "Report sync_card_ledger drift (pre-merge tracking, non-blocking)"
        self.assertIn(marker, WORKFLOW)
        step = WORKFLOW.split(marker, 1)[1].split("\n      - name:", 1)[0]
        self.assertIn("python3 scripts/sync_card_ledger.py --check", step)
        self.assertIn("::warning", step)
        self.assertIn("exit 0", step)

    def test_docs_describe_premerge_operation_and_migration_stages(self):
        for text in ("sync_card_ledger.py --check", "report-only", "必須化", "自動PR停止"):
            self.assertIn(text, DOC)


if __name__ == "__main__":
    unittest.main()
