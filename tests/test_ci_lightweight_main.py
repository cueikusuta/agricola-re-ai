"""Contract tests for the lightweight main-push Rust CI path."""

from pathlib import Path
import re
import unittest


ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"


class LightweightMainCiContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.workflow = WORKFLOW.read_text(encoding="utf-8")

    def job_block(self, name):
        marker = f"\n  {name}:\n"
        start = self.workflow.index(marker) + len(marker)
        next_job = re.search(r"\n  [a-zA-Z0-9_-]+:\n", self.workflow[start:])
        end = start + next_job.start() if next_job else len(self.workflow)
        return self.workflow[start:end]

    def test_main_push_keeps_lint_and_unit_but_skips_integration(self):
        unit = self.job_block("test-unit")
        integration = self.job_block("test-integration")
        self.assertIn(
            "github.event_name == 'push' && github.ref == 'refs/heads/main'",
            unit,
        )
        self.assertIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            integration,
        )

    def test_main_push_skips_full_single_test_path_without_losing_data_specs(self):
        test_job = self.job_block("test")
        self.assertIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            test_job,
        )
        self.assertIn(
            "needs.changes.outputs.data_specs == 'true'",
            test_job,
        )

    def test_main_push_skips_benchmark_and_adaptive_planning(self):
        benchmark = self.job_block("benchmark")
        self.assertIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            benchmark,
        )
        self.assertIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            self.workflow,
        )

    def test_gate_accepts_main_push_unit_only_result(self):
        gate = self.job_block("gate")
        self.assertIn(
            "MAIN_PUSH: ${{ github.event_name == 'push' && github.ref == 'refs/heads/main' }}",
            gate,
        )
        self.assertIn(
            '[[ "$TEST" == skipped && "$TEST_UNIT" == success && "$TEST_INTEGRATION" == skipped && "$PERFORMANCE" == skipped ]] || exit 1',
            gate,
        )


if __name__ == "__main__":
    unittest.main()
