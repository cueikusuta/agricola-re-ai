"""Contract tests for the arena/* ordering gate (docs/ci-arena-fail-fast-ordering.md)."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW_DIR = ROOT / ".github" / "workflows"
HEAVY_JOBS = ("test", "test-unit", "test-suite", "test-shards", "build-integration-lib", "build-unit-archive", "benchmark")


class RustCiArenaOrderingContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.workflow = (WORKFLOW_DIR / "ci.yml").read_text(encoding="utf-8")

    def job_block(self, name):
        marker = f"\n  {name}:\n"
        start = self.workflow.index(marker) + len(marker)
        next_job = re.search(r"\n  [a-zA-Z0-9_-]+:\n", self.workflow[start:])
        end = start + next_job.start() if next_job else len(self.workflow)
        return self.workflow[start:end]

    def test_lint_job_is_arena_only_and_runs_the_shared_lint_workflow(self):
        block = self.job_block("lint")
        self.assertIn("github.event_name == 'pull_request' && startsWith(github.head_ref, 'arena/')", block)
        self.assertIn("uses: ./.github/workflows/rust-lint.yml", block)
        self.assertNotIn("runs-on:", block)

    def test_lint_parallel_job_covers_every_other_event(self):
        block = self.job_block("lint-parallel")
        self.assertIn("!(github.event_name == 'pull_request' && startsWith(github.head_ref, 'arena/'))", block)
        self.assertIn("uses: ./.github/workflows/rust-lint.yml", block)

    def test_heavy_jobs_wait_for_lint(self):
        for job in HEAVY_JOBS:
            block = self.job_block(job)
            needs = re.search(r"    needs: \[([^\]]*)\]\n", block)
            self.assertIsNotNone(needs, job)
            self.assertIn("lint", [part.strip() for part in needs.group(1).split(",")], job)
            self.assertNotIn("needs.lint.result == 'failure'", block, job)

    def test_gate_accepts_exactly_one_applicable_lint_job(self):
        block = self.job_block("gate")
        self.assertIn("needs: [changes, lint, lint-parallel, test, test-unit, test-suite, test-shards, benchmark]", block)
        self.assertIn("LINT: ${{ needs.lint.result }}", block)
        self.assertIn("LINT_PARALLEL: ${{ needs.lint-parallel.result }}", block)
        self.assertIn('if [[ "$LINT" == skipped ]]; then', block)
        self.assertIn('if [[ "$LINT_EFFECTIVE" != success ]]; then', block)

    def test_autofix_follows_either_lint_failure(self):
        block = self.job_block("rustfmt-autofix")
        self.assertIn("needs: [changes, lint, lint-parallel]", block)
        self.assertIn("needs.lint.result == 'failure' || needs.lint-parallel.result == 'failure'", block)

    def test_shared_lint_workflow_keeps_the_clippy_check(self):
        text = (WORKFLOW_DIR / "rust-lint.yml").read_text(encoding="utf-8")
        self.assertIn("on:\n  workflow_call:", text)
        self.assertIn("cargo clippy --locked --all-targets --all-features -- -D warnings", text)
        self.assertIn("python3 scripts/check_web_decision_types.py", text)
        self.assertIn("cargo fmt --all -- --check", text)


class WebE2eArenaOrderingContract(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.workflow = (WORKFLOW_DIR / "web-e2e.yml").read_text(encoding="utf-8")

    def test_workflow_run_triggers_after_rust_ci(self):
        self.assertIn(
            '  workflow_run:\n    workflows: ["Rust CI"]\n    types: [completed]\n    branches:\n      - \'arena/**\'\n',
            self.workflow,
        )

    def test_pull_request_trigger_skips_arena(self):
        self.assertIn("github.event.pull_request.draft != true && !startsWith(github.head_ref, 'arena/')", self.workflow)

    def test_workflow_run_requires_successful_same_repo_arena_pr(self):
        self.assertIn("github.event.workflow_run.event == 'pull_request'", self.workflow)
        self.assertIn("github.event.workflow_run.conclusion == 'success'", self.workflow)
        self.assertIn("github.event.workflow_run.head_repository.full_name == github.repository", self.workflow)
        self.assertIn("startsWith(github.event.workflow_run.head_branch, 'arena/')", self.workflow)

    def test_workflow_run_skips_draft_and_non_web_diffs(self):
        self.assertIn("mode=none", self.workflow)
        self.assertIn("arena draft PR runs its browser gate after ready_for_review", self.workflow)
        self.assertIn("arena PR does not touch web-e2e paths", self.workflow)

    def test_build_server_skips_arena_pull_request_runs(self):
        self.assertIn(
            "!(github.event_name == 'pull_request' && (github.event.pull_request.draft == true || startsWith(github.head_ref, 'arena/')))",
            self.workflow,
        )

    def test_build_server_skips_ineligible_workflow_run_events(self):
        self.assertIn(
            "!(github.event_name == 'workflow_run' && !(github.event.workflow_run.event == 'pull_request' && github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.head_repository.full_name == github.repository && startsWith(github.event.workflow_run.head_branch, 'arena/')))",
            self.workflow,
        )

    def test_concurrency_groups_workflow_run_by_pr_number(self):
        self.assertIn(
            "group: web-e2e-${{ github.event.pull_request.number || github.event.workflow_run.pull_requests[0].number || github.ref }}",
            self.workflow,
        )

    def job_block(self, name):
        marker = f"\n  {name}:\n"
        start = self.workflow.index(marker) + len(marker)
        next_job = re.search(r"\n  [a-zA-Z0-9_-]+:\n", self.workflow[start:])
        end = start + next_job.start() if next_job else len(self.workflow)
        return self.workflow[start:end]

    def test_arena_path_gate_precedes_checkout_in_both_jobs(self):
        for job in ("select", "build-server"):
            block = self.job_block(job)
            self.assertIn("id: gate", block, job)
            self.assertLess(block.index("id: gate"), block.index("actions/checkout@"), job)
            self.assertIn("if: ${{ steps.gate.outputs.skip != 'true' }}", block, job)
        self.assertIn("steps.pick.outputs.mode || steps.gate.outputs.mode", self.workflow)

    def test_arena_path_gate_uses_the_pull_request_files_and_fails_open(self):
        block = self.job_block("build-server")
        self.assertIn('pulls/$PR_NUMBER/files?per_page=100', block)
        self.assertIn("running as before", block)
        self.assertIn("gh api --paginate", block)

    def test_workflow_run_jobs_use_the_run_head_instead_of_main(self):
        self.assertNotIn("HEAD_SHA: ${{ github.sha }}", self.workflow)
        self.assertIn("HEAD_SHA: ${{ github.event.workflow_run.head_sha || github.sha }}", self.workflow)
        for job in ("select", "build-server", "browser-ui"):
            self.assertIn("ref: ${{ github.event.workflow_run.head_sha || github.sha }}", self.job_block(job), job)


if __name__ == "__main__":
    unittest.main()
