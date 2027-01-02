"""Contract tests for the lightweight main-push Rust CI path."""

from pathlib import Path
import os
import re
import subprocess
import unittest


ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"


class LightweightMainCiContractTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.workflow = WORKFLOW.read_text(encoding="utf-8")
        gate = cls.workflow.split("\n  gate:\n", 1)[1]
        run = gate.split("        run: |\n", 1)[1]
        lines = []
        for line in run.splitlines():
            if line.startswith("          "):
                lines.append(line[10:])
            elif line.strip():
                break
        cls.gate_script = "\n".join(lines)

    def job_block(self, name):
        marker = f"\n  {name}:\n"
        start = self.workflow.index(marker) + len(marker)
        next_job = re.search(r"\n  [a-zA-Z0-9_-]+:\n", self.workflow[start:])
        end = start + next_job.start() if next_job else len(self.workflow)
        return self.workflow[start:end]

    def run_gate(self, **overrides):
        env = {
            "CHANGES": "success",
            "MAIN_PUSH": "false",
            "MAIN_VERIFY_DUE": "true",
            "RUST": "false",
            "DATA_SPECS": "false",
            "BENCHMARK": "false",
            "BUILD_MODE": "single",
            "LINT": "skipped",
            "TEST": "skipped",
            "TEST_UNIT": "skipped",
            "TEST_SUITE": "skipped",
            "TEST_INTEGRATION": "skipped",
            "TEST_SHARDS": "skipped",
            "PERFORMANCE": "skipped",
        }
        env.update(overrides)
        return subprocess.run(
            ["bash", "-c", self.gate_script],
            env={**os.environ, **env},
            text=True,
            capture_output=True,
            check=False,
        )

    def test_concurrency_isolates_manual_dispatch_from_main_push(self):
        self.assertIn(
            "format('dispatch-{0}', github.ref)",
            self.workflow,
        )

    def test_unit_job_follows_adaptive_unit_shard_matrix(self):
        unit = self.job_block("test-unit")
        self.assertIn("shard: ${{ fromJson(needs.changes.outputs.unit_shards) }}", unit)
        self.assertIn(
            '--partition "slice:${{ matrix.shard }}/${{ needs.changes.outputs.unit_shard_total }}"',
            unit,
        )
        changes = self.job_block("changes")
        self.assertIn("unit_shards: ${{ steps.build_plan.outputs.unit_shards || steps.main_unit_plan.outputs.unit_shards || '[1]' }}", changes)
        self.assertIn("unit_shard_total: ${{ steps.build_plan.outputs.unit_shard_total || steps.main_unit_plan.outputs.unit_shard_total || '1' }}", changes)

    def test_format_check_gates_heavy_jobs(self):
        changes = self.job_block("changes")
        self.assertIn("cargo fmt --all -- --check", changes)
        self.assertIn("if: ${{ steps.fmt_gate.outputs.needed == 'true' }}", changes)
        self.assertNotIn("\n  format-check:\n", self.workflow)
        for name in ("test", "test-unit", "test-suite"):
            self.assertIn("needs: [changes, lint]", self.job_block(name))
        shards = self.job_block("test-shards")
        self.assertIn("needs: [changes, lint, build-unit-archive, build-integration-lib]", shards)
        self.assertIn("needs.changes.result == 'success'", shards)
        self.assertNotIn("\n  test-integration:\n", self.workflow)

    def test_split3_shares_the_integration_library_build(self):
        build = self.job_block("build-integration-lib")
        self.assertIn("build_mode == 'split3'", build)
        self.assertIn("cargo build --lib --profile ci-test --locked", build)
        self.assertIn("rust-ci-integration-lib-v2-${{ runner.os }}-${{ github.run_id }}-${{ github.sha }}", build)
        # Cargo fingerprints workspace sources by mtime; both jobs pin the same
        # timestamp so the restored library counts as fresh in the shards.
        self.assertIn("touch -d '2020-01-01T00:00:00Z'", build)
        # The handoff must carry the unit's fingerprint and deps artifacts, or
        # Cargo treats the restored rlib as unbuilt and recompiles the lib.
        self.assertIn("target/ci-test/deps/libagricola_re_ai-*", build)
        self.assertIn("target/ci-test/.fingerprint/agricola-re-ai-*", build)
        shards = self.job_block("test-shards")
        self.assertIn("Restore the shared ci-test library", shards)
        self.assertIn("rust-ci-integration-lib-v2-${{ runner.os }}-${{ github.run_id }}-${{ github.sha }}", shards)
        self.assertIn("touch -d '2020-01-01T00:00:00Z'", shards)
        self.assertIn("target/ci-test/deps/libagricola_re_ai-*", shards)
        self.assertIn("target/ci-test/.fingerprint/agricola-re-ai-*", shards)
        cleanup = self.job_block("cleanup-unit-archive")
        self.assertIn("LIB_CACHE_KEY: rust-ci-integration-lib-v2", cleanup)

    def test_main_push_keeps_lint_and_unit_but_skips_integration(self):
        unit = self.job_block("test-unit")
        suite = self.job_block("test-suite")
        self.assertIn(
            "github.event_name == 'push' && github.ref == 'refs/heads/main'",
            unit,
        )
        self.assertIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            suite,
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

    def test_main_push_runs_benchmark_only_when_verify_due(self):
        benchmark = self.job_block("benchmark")
        self.assertIn(
            "needs.changes.outputs.main_verify_due == 'true'",
            benchmark,
        )
        self.assertNotIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            benchmark,
        )
        self.assertIn(
            "!(github.event_name == 'push' && github.ref == 'refs/heads/main')",
            self.job_block("changes"),
        )

    def test_gate_accepts_main_push_unit_only_result(self):
        gate = self.job_block("gate")
        self.assertIn(
            "MAIN_PUSH: ${{ github.event_name == 'push' && github.ref == 'refs/heads/main' }}",
            gate,
        )
        self.assertIn(
            '[[ "$TEST" == skipped && "$TEST_UNIT" == success && "$TEST_SUITE" == skipped && "$TEST_SHARDS" == skipped ]] || exit 1',
            gate,
        )
        self.assertIn(
            'if [[ "$BENCHMARK" == true ]]; then\n                  [[ "$PERFORMANCE" == success ]] || exit 1',
            gate,
        )
        result = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="success",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("validation_scope=main-unit-only", result.stdout)

    def test_main_batch_skip_accepts_only_skipped_jobs(self):
        skipped = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            MAIN_VERIFY_DUE="false",
            LINT="skipped",
            TEST="skipped",
            TEST_UNIT="skipped",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertEqual(0, skipped.returncode, skipped.stderr)
        self.assertIn("validation_scope=main-batch-skipped", skipped.stdout)
        ran = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            MAIN_VERIFY_DUE="false",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="skipped",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertNotEqual(0, ran.returncode)
        failed = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            MAIN_VERIFY_DUE="false",
            LINT="skipped",
            TEST="skipped",
            TEST_UNIT="failure",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertNotEqual(0, failed.returncode)

    def test_benchmark_path_filter_and_label_opt_in(self):
        changes = self.job_block("changes")
        self.assertIn("id: perf", changes)
        self.assertIn("predicate-quantifier: some-with-excludes", changes)
        self.assertIn("- 'Cargo.toml'", changes)
        self.assertIn("- 'build.rs'", changes)
        self.assertIn("'!src/web.rs'", changes)
        self.assertIn("'!src/web/**'", changes)
        # PRs opt in with the `perf` label; the path filter only decides which
        # main pushes run the benchmark in their 4-hour verify bucket.
        self.assertIn(
            "(github.event_name == 'pull_request' && contains(github.event.pull_request.labels.*.name, 'perf'))",
            changes,
        )
        self.assertIn(
            "(github.event_name == 'push' && github.ref == 'refs/heads/main' && steps.perf.outputs.benchmark == 'true')",
            changes,
        )
        self.assertNotIn(
            "|| steps.perf.outputs.benchmark == 'true' ||",
            changes,
        )
        benchmark = self.job_block("benchmark")
        self.assertIn("needs.changes.outputs.benchmark == 'true'", benchmark)

    def test_main_push_gate_requires_benchmark_when_scheduled(self):
        ran = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="success",
            TEST_INTEGRATION="skipped",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertEqual(0, ran.returncode, ran.stderr)
        self.assertIn("validation_scope=main-unit-only", ran.stdout)
        skipped_failure = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="success",
            TEST_INTEGRATION="skipped",
            BENCHMARK="true",
            PERFORMANCE="failure",
        )
        self.assertNotEqual(0, skipped_failure.returncode)
        unexpected = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="success",
            TEST_INTEGRATION="skipped",
            BENCHMARK="false",
            PERFORMANCE="success",
        )
        self.assertNotEqual(0, unexpected.returncode)

    def test_pr_gate_accepts_skipped_benchmark_when_not_applicable(self):
        result = self.run_gate(
            RUST="true",
            BUILD_MODE="split",
            LINT="success",
            TEST="skipped",
            TEST_SUITE="success",
            BENCHMARK="false",
            PERFORMANCE="skipped",
        )
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("benchmark=false", result.stdout)

    def test_pr_paths_ignore_main_batch_skip(self):
        result = self.run_gate(
            MAIN_PUSH="false",
            MAIN_VERIFY_DUE="false",
            RUST="true",
            BUILD_MODE="split",
            LINT="success",
            TEST="skipped",
            TEST_SUITE="success",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("validation_scope=full", result.stdout)

    def test_main_gate_rejects_missing_unit_and_unexpected_integration(self):
        unit_missing = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="failure",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertNotEqual(0, unit_missing.returncode)
        integration_ran = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="success",
            TEST_SUITE="success",
            PERFORMANCE="skipped",
        )
        self.assertNotEqual(0, integration_ran.returncode)

    def test_pr_full_gate_requires_the_suite_and_benchmark(self):
        full = self.run_gate(
            RUST="true",
            BUILD_MODE="split",
            LINT="success",
            TEST="skipped",
            TEST_SUITE="success",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertEqual(0, full.returncode, full.stderr)
        self.assertIn("validation_scope=full", full.stdout)
        missing_suite = self.run_gate(
            RUST="true",
            BUILD_MODE="split",
            LINT="success",
            TEST="skipped",
            TEST_SUITE="failure",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertNotEqual(0, missing_suite.returncode)
        missing_benchmark = self.run_gate(
            RUST="true",
            BUILD_MODE="split",
            LINT="success",
            TEST="skipped",
            TEST_SUITE="success",
            BENCHMARK="true",
            PERFORMANCE="failure",
        )
        self.assertNotEqual(0, missing_benchmark.returncode)

    def test_split_path_runs_unit_and_integration_as_a_fail_fast_matrix(self):
        suite = self.job_block("test-suite")
        self.assertIn("fail-fast: true", suite)
        self.assertIn("suite: [unit, integration]", suite)
        self.assertIn("name: cargo test (${{ matrix.suite }} 1/1)", suite)
        self.assertIn("needs.changes.outputs.build_mode == 'split'", suite)
        unit = self.job_block("test-unit")
        self.assertNotIn("needs.changes.outputs.build_mode == 'split'", unit)
        self.assertNotIn("\n  test-integration:\n", self.workflow)
        self.assertNotIn("\n  test-unit-archive:\n", self.workflow)

    def test_split3_gate_requires_the_shared_shards_job(self):
        full = self.run_gate(
            RUST="true",
            BUILD_MODE="split3",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="skipped",
            TEST_INTEGRATION="skipped",
            TEST_SHARDS="success",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertEqual(0, full.returncode, full.stderr)
        missing_shards = self.run_gate(
            RUST="true",
            BUILD_MODE="split3",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="skipped",
            TEST_INTEGRATION="skipped",
            TEST_SHARDS="failure",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertNotEqual(0, missing_shards.returncode)
        legacy_unit_ran = self.run_gate(
            RUST="true",
            BUILD_MODE="split3",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="success",
            TEST_INTEGRATION="success",
            TEST_SHARDS="success",
            BENCHMARK="true",
            PERFORMANCE="success",
        )
        self.assertNotEqual(0, legacy_unit_ran.returncode)

    def test_split3_shards_job_runs_both_suites_in_one_matrix(self):
        shards = self.job_block("test-shards")
        self.assertIn('name: cargo test (${{ matrix.suite }} ${{ matrix.shard }}/${{ matrix.total }})', shards)
        self.assertIn("include: ${{ fromJson(needs.changes.outputs.suite_matrix) }}", shards)
        self.assertIn("fail-fast: true", shards)
        self.assertNotIn("matrix.suite ==", shards.split("steps:", 1)[0])
        # Swatinem/rust-cache hashes RUSTFLAGS into its cache key, so the flags
        # must be job-level env (they were step-level once and the integration
        # shards missed the dependency cache, 31 s -> 127 s build step).
        head, steps = shards.split("steps:", 1)
        self.assertIn('RUSTFLAGS: "-Z threads=4"', head)
        self.assertIn('RUSTC_BOOTSTRAP: "1"', head)
        self.assertNotIn("RUSTFLAGS", steps)
        self.assertIn("--archive-file ci-archive/unit.tar.zst --workspace-remap .", shards)
        self.assertIn(
            '--partition "slice:${{ matrix.shard }}/${{ matrix.total }}"',
            shards,
        )
        changes = self.job_block("changes")
        self.assertIn(
            "suite_matrix: ${{ steps.build_plan.outputs.suite_matrix || steps.main_unit_plan.outputs.suite_matrix || '[]' }}",
            changes,
        )

    def test_main_push_plans_the_shared_unit_archive_shards(self):
        changes = self.job_block("changes")
        self.assertIn("id: main_unit_plan", changes)
        self.assertIn("echo 'build_mode=split3' >> \"$GITHUB_OUTPUT\"", changes)
        self.assertIn("echo 'unit_shards=[1,2]' >> \"$GITHUB_OUTPUT\"", changes)
        self.assertIn("echo 'unit_shard_total=2' >> \"$GITHUB_OUTPUT\"", changes)
        self.assertIn(
            "build_mode: ${{ steps.build_plan.outputs.build_mode || steps.main_unit_plan.outputs.build_mode || 'single' }}",
            changes,
        )
        unit = self.job_block("test-unit")
        self.assertIn("github.ref == 'refs/heads/main' && needs.changes.outputs.build_mode == 'single'", unit)
        archive = self.job_block("build-unit-archive")
        self.assertNotIn("!(github.event_name == 'push' && github.ref == 'refs/heads/main')", archive)
        self.assertIn("needs.changes.outputs.main_verify_due == 'true'", archive)
        cleanup = self.job_block("cleanup-unit-archive")
        self.assertNotIn("!(github.event_name == 'push' && github.ref == 'refs/heads/main')", cleanup)

    def test_gate_accepts_main_push_archived_unit_shards(self):
        result = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            BUILD_MODE="split3",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="skipped",
            TEST_SHARDS="success",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("validation_scope=main-unit-only", result.stdout)
        missing_archive = self.run_gate(
            MAIN_PUSH="true",
            RUST="true",
            BUILD_MODE="split3",
            LINT="success",
            TEST="skipped",
            TEST_UNIT="skipped",
            TEST_SHARDS="skipped",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertNotEqual(0, missing_archive.returncode)

    def test_warm_ci_test_deps_job_seeds_the_pr_dependency_cache(self):
        warm = self.job_block("warm-ci-test-deps")
        integration = self.job_block("test-shards")
        self.assertIn("needs: [changes]", warm)
        self.assertIn("needs.changes.outputs.main_verify_due == 'true'", warm)
        self.assertIn("github.event_name == 'push' && github.ref == 'refs/heads/main'", warm)
        self.assertNotIn("pull_request", warm)
        self.assertIn("shared-key: ci-test-deps-v5", integration)
        self.assertIn("shared-key: ci-test-deps-v5", warm)
        # Cargo records Cargo.toml/Cargo.lock mtimes in every unit fingerprint,
        # so the seeder must pin them like the integration shards do.
        self.assertIn("Normalize source mtimes", warm)
        self.assertIn("touch -d '2020-01-01T00:00:00Z'", warm)
        self.assertIn("Normalize source mtimes", self.job_block("test"))
        self.assertIn("add-job-id-key: 'false'", warm)
        self.assertIn("cache-workspace-crates: 'false'", warm)
        self.assertIn("cargo build --lib --profile ci-test --locked", warm)
        self.assertIn("steps.cargo_cache.outputs.cache-hit != 'true'", warm)
        self.assertNotIn("warm-ci-test-deps", self.job_block("gate"))

    def test_main_data_specs_only_remains_supported(self):
        result = self.run_gate(
            MAIN_PUSH="true",
            RUST="false",
            DATA_SPECS="true",
            LINT="skipped",
            TEST="success",
            TEST_UNIT="skipped",
            TEST_INTEGRATION="skipped",
            PERFORMANCE="skipped",
        )
        self.assertEqual(0, result.returncode, result.stderr)
        self.assertIn("validation_scope=data-specs-only", result.stdout)


if __name__ == "__main__":
    unittest.main()
