"""Contract tests for scripts/select-e2e-tests.cjs (web E2E test selection)."""
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "select-e2e-tests.cjs"


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8")


def parse_outputs(text):
    outputs = {}
    lines = text.splitlines()
    index = 0
    while index < len(lines):
        line = lines[index]
        if "<<" in line:
            key, delimiter = line.split("<<", 1)
            value = []
            index += 1
            while lines[index] != delimiter:
                value.append(lines[index])
                index += 1
            outputs[key] = "\n".join(value)
        elif "=" in line:
            key, value = line.split("=", 1)
            outputs[key] = value
        index += 1
    return outputs


class SelectE2eTestsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.repo = Path(self.tmp.name)
        e2e = self.repo / "tests" / "e2e"
        write(e2e / "d068-small-basket.test.cjs", 'require("./support/helper-d068.cjs");\n')
        write(e2e / "d101-something.test.cjs", 'require("./support/shared.cjs");\n')
        write(e2e / "e091-plow-builder.test.cjs", 'require("./support/shared.cjs");\n')
        write(e2e / "smoke.test.cjs", '"use strict";\n')
        write(e2e / "support" / "helper-d068.cjs", '"use strict";\n')
        write(e2e / "support" / "shared.cjs", 'require("./base.cjs");\n')
        write(e2e / "support" / "base.cjs", '"use strict";\n')
        write(e2e / "fixtures" / "save.json.gz", "x\n")
        self.changed_file = self.repo / "changed.txt"
        self.changed_file.write_text("", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def run_selector(self, changed, *extra):
        self.changed_file.write_text("\n".join(changed) + "\n", encoding="utf-8")
        output_file = self.repo / "github-output.txt"
        if output_file.exists():
            output_file.unlink()
        args = [
            "node", str(SCRIPT),
            "--root", str(self.repo),
            "--changed-file", str(self.changed_file),
            "--github-output", str(output_file),
            *extra,
        ]
        result = subprocess.run(args, cwd=self.repo, stdout=subprocess.PIPE,
                                stderr=subprocess.PIPE, text=True, check=True)
        outputs = parse_outputs(output_file.read_text(encoding="utf-8"))
        return outputs, result.stdout

    def assert_full(self, outputs):
        self.assertEqual(outputs["mode"], "full")
        self.assertEqual(outputs["files"], "")
        self.assertEqual(outputs["shards"], "[1,2,3,4]")
        self.assertEqual(outputs["shard_total"], "4")

    def assert_selected(self, outputs, files):
        self.assertEqual(outputs["mode"], "selected")
        self.assertEqual(outputs["files"].splitlines(), sorted(files))
        self.assertEqual(outputs["shards"], "[1]")
        self.assertEqual(outputs["shard_total"], "1")

    def test_changed_test_file_runs_only_that_file(self):
        outputs, _ = self.run_selector(["tests/e2e/smoke.test.cjs"])
        self.assert_selected(outputs, ["tests/e2e/smoke.test.cjs"])

    def test_ledger_rows_select_matching_card_tests(self):
        outputs, _ = self.run_selector(
            ["data/bga-card-base-ledger.csv"], "--ledger-cards", "D068,D101")
        self.assert_selected(outputs, [
            "tests/e2e/d068-small-basket.test.cjs",
            "tests/e2e/d101-something.test.cjs",
        ])

    def test_card_spec_change_selects_matching_test(self):
        outputs, _ = self.run_selector(["data/bga-card-specs/E091.json"])
        self.assert_selected(outputs, ["tests/e2e/e091-plow-builder.test.cjs"])

    def test_docs_changes_do_not_widen_selection(self):
        outputs, _ = self.run_selector([
            "tests/e2e/smoke.test.cjs",
            "docs/note.md",
            "CHANGELOG.md",
        ])
        self.assert_selected(outputs, ["tests/e2e/smoke.test.cjs"])

    def test_helper_change_selects_only_dependent_tests(self):
        outputs, _ = self.run_selector(["tests/e2e/support/helper-d068.cjs"])
        self.assert_selected(outputs, ["tests/e2e/d068-small-basket.test.cjs"])

    def test_transitive_helper_change_selects_dependent_tests(self):
        outputs, _ = self.run_selector(["tests/e2e/support/base.cjs"])
        self.assert_selected(outputs, [
            "tests/e2e/d101-something.test.cjs",
            "tests/e2e/e091-plow-builder.test.cjs",
        ])

    def test_shared_web_src_forces_full_suite(self):
        outputs, _ = self.run_selector(["src/web.rs"])
        self.assert_full(outputs)

    def test_web_ui_change_forces_full_suite(self):
        outputs, _ = self.run_selector(["web/index.html"])
        self.assert_full(outputs)

    def test_unknown_source_path_forces_full_suite(self):
        outputs, _ = self.run_selector([
            "src/cards/band_a.rs",
            "tests/e2e/smoke.test.cjs",
        ])
        self.assert_full(outputs)

    def test_workflow_change_forces_full_suite(self):
        outputs, _ = self.run_selector([".github/workflows/web-e2e.yml"])
        self.assert_full(outputs)

    def test_unrelated_workflow_change_does_not_widen_selection(self):
        outputs, _ = self.run_selector([
            "tests/e2e/smoke.test.cjs",
            ".github/workflows/ci.yml",
        ])
        self.assert_selected(outputs, ["tests/e2e/smoke.test.cjs"])

    def test_rust_test_only_sources_do_not_widen_selection(self):
        outputs, _ = self.run_selector([
            "src/web/tests.rs",
            "src/web/tests/a037.rs",
            "src/card_events/counter_card_tests.rs",
            "src/cards/band_a_tests.rs",
            "tests/e036_herbal_garden.rs",
        ])
        self.assertEqual(outputs["mode"], "none")

    def test_rust_integration_test_change_keeps_narrow_selection(self):
        outputs, _ = self.run_selector([
            "tests/e2e/smoke.test.cjs",
            "tests/e036_herbal_garden.rs",
        ])
        self.assert_selected(outputs, ["tests/e2e/smoke.test.cjs"])

    def test_non_e2e_metadata_changes_do_not_widen_selection(self):
        outputs, _ = self.run_selector([
            "tests/e2e/smoke.test.cjs",
            "data/bga-card-tests/E036.json",
            "scripts/e2e-durations.json",
        ])
        self.assert_selected(outputs, ["tests/e2e/smoke.test.cjs"])

    def test_fixture_change_forces_full_suite(self):
        outputs, _ = self.run_selector(["tests/e2e/fixtures/save.json.gz"])
        self.assert_full(outputs)

    def test_ledger_row_without_test_file_selects_none(self):
        outputs, _ = self.run_selector(
            ["data/bga-card-base-ledger.csv"], "--ledger-cards", "A001")
        self.assertEqual(outputs["mode"], "none")
        self.assertEqual(outputs["files"], "")

    def test_ledger_change_without_card_ids_falls_back_to_full_suite(self):
        outputs, _ = self.run_selector(["data/bga-card-base-ledger.csv"])
        self.assert_full(outputs)
        self.assertIn("ledger changed without a card diff", outputs["reason"])

    def test_full_flag_forces_full_suite(self):
        output_file = self.repo / "github-output.txt"
        result = subprocess.run(
            ["node", str(SCRIPT), "--root", str(self.repo), "--full", "non-PR event",
             "--github-output", str(output_file)],
            cwd=self.repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            check=True,
        )
        outputs = parse_outputs(output_file.read_text(encoding="utf-8"))
        self.assert_full(outputs)
        self.assertIn("non-PR event", outputs["reason"])
        self.assertIn("full suite requested", result.stdout)

    def test_two_dot_diff_used_when_merge_base_is_unavailable(self):
        def git(*args):
            subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@example.com", *args],
                cwd=self.repo, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
            )

        git("init", "-q")
        git("add", "-A")
        git("commit", "-q", "-m", "base")
        base = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.repo,
                              check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
        git("checkout", "-q", "--orphan", "other")
        write(self.repo / "tests" / "e2e" / "smoke.test.cjs", '"use strict";\n// changed\n')
        git("add", "-A")
        git("commit", "-q", "-m", "orphan head")
        head = subprocess.run(["git", "rev-parse", "HEAD"], cwd=self.repo,
                              check=True, stdout=subprocess.PIPE, text=True).stdout.strip()
        output_file = self.repo / "github-output.txt"
        subprocess.run(
            ["node", str(SCRIPT), "--root", str(self.repo), "--base", base, "--head", head,
             "--github-output", str(output_file)],
            cwd=self.repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            check=True,
        )
        outputs = parse_outputs(output_file.read_text(encoding="utf-8"))
        self.assertEqual(outputs["mode"], "selected")
        self.assertNotIn("fell back", outputs["reason"])
        self.assertIn("tests/e2e/smoke.test.cjs", outputs["files"].splitlines())

    def test_invalid_base_falls_back_to_full_suite(self):
        output_file = self.repo / "github-output.txt"
        result = subprocess.run(
            ["node", str(SCRIPT), "--root", str(self.repo), "--base", "deadbeef",
             "--head", "deadbeef", "--github-output", str(output_file)],
            cwd=self.repo, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        self.assertEqual(result.returncode, 0)
        outputs = parse_outputs(output_file.read_text(encoding="utf-8"))
        self.assert_full(outputs)
        self.assertIn("fell back", outputs["reason"])

    def _build_pull_request_merge_history(self):
        origin = self.repo / "origin"
        origin.mkdir()

        def git(*args):
            return subprocess.run(
                ["git", "-c", "user.name=t", "-c", "user.email=t@example.com",
                 "-c", "commit.gpgsign=false", *args],
                cwd=origin, check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
                text=True,
            ).stdout.strip()

        git("init", "-q", "-b", "main")
        write(origin / "tests" / "e2e" / "smoke.test.cjs", '"use strict";\n')
        git("add", "-A")
        git("commit", "-q", "-m", "base")
        stale_base = git("rev-parse", "HEAD")
        git("checkout", "-q", "-b", "feature")
        write(origin / "tests" / "e2e" / "feature.test.cjs", '"use strict";\n')
        git("add", "-A")
        git("commit", "-q", "-m", "pull request change")
        pr_head = git("rev-parse", "HEAD")
        git("checkout", "-q", "main")
        write(origin / "tests" / "e2e" / "main-side.test.cjs", '"use strict";\n')
        git("add", "-A")
        git("commit", "-q", "-m", "base branch advanced")
        merge_base = git("rev-parse", "HEAD")
        git("merge", "-q", "--no-ff", "feature", "-m", "Merge pull request")
        merge_commit = git("rev-parse", "HEAD")
        # GitHub allows fetching an arbitrary commit by SHA in this scenario too.
        git("config", "uploadpack.allowAnySHA1InWant", "true")
        return origin, stale_base, pr_head, merge_base, merge_commit

    def _run_history_selector(self, root, base, head, *extra):
        output_file = self.repo / "history-output.txt"
        if output_file.exists():
            output_file.unlink()
        subprocess.run(
            ["node", str(SCRIPT), "--root", str(root), "--base", base, "--head", head,
             "--github-output", str(output_file), *extra],
            cwd=root, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
            check=True,
        )
        return parse_outputs(output_file.read_text(encoding="utf-8"))

    def test_pr_merge_commit_diffs_against_merge_parent_not_stale_base(self):
        origin, stale_base, pr_head, _merge_base, merge_commit = self._build_pull_request_merge_history()
        outputs = self._run_history_selector(
            origin, stale_base, merge_commit, "--pr-head-sha", pr_head)
        self.assert_selected(outputs, ["tests/e2e/feature.test.cjs"])

    def test_stale_base_without_pr_head_sha_still_diffs_base_branch_changes(self):
        origin, stale_base, _pr_head, _merge_base, merge_commit = self._build_pull_request_merge_history()
        outputs = self._run_history_selector(origin, stale_base, merge_commit)
        self.assert_selected(outputs, [
            "tests/e2e/feature.test.cjs",
            "tests/e2e/main-side.test.cjs",
        ])

    def test_pr_head_sha_ignored_when_head_is_not_a_pull_request_merge_commit(self):
        origin, stale_base, pr_head, _merge_base, merge_commit = self._build_pull_request_merge_history()
        outputs = self._run_history_selector(
            origin, stale_base, merge_commit, "--pr-head-sha", merge_commit)
        self.assert_selected(outputs, [
            "tests/e2e/feature.test.cjs",
            "tests/e2e/main-side.test.cjs",
        ])

    def test_pr_merge_parent_is_fetched_in_a_shallow_single_commit_checkout(self):
        origin, stale_base, pr_head, _merge_base, merge_commit = self._build_pull_request_merge_history()
        shallow = self.repo / "shallow"
        subprocess.run(
            ["git", "clone", "-q", "--depth=1", "--no-local", str(origin), str(shallow)],
            check=True, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        )
        outputs = self._run_history_selector(
            shallow, stale_base, merge_commit, "--pr-head-sha", pr_head)
        self.assert_selected(outputs, ["tests/e2e/feature.test.cjs"])


if __name__ == "__main__":
    unittest.main()
