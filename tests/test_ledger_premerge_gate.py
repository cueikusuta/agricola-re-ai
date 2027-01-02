"""Fail-closed pre-merge ledger gate with normalized base/head diff and override checks."""
import argparse
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location(
    "ledger_premerge_gate", ROOT / "scripts" / "ledger_premerge_gate.py"
)
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)

BASE = "a" * 40
HEAD = "b" * 40


def _args(**overrides):
    defaults = {
        "mode": "required",
        "scope_json": None,
        "body_file": None,
        "changed_files_file": None,
        "ledger_ids_file": None,
        "base_sha": BASE,
        "head_sha": HEAD,
        "repo": None,
        "pr": None,
        "override_actors": "",
        "summary": None,
    }
    defaults.update(overrides)
    return argparse.Namespace(**defaults)


def _scope(**overrides):
    scope = {
        "kind": "cards",
        "cards": ["A001"],
        "shared_paths": [],
        "ledger_ids": [],
        "base_sha": BASE,
        "head_sha": HEAD,
    }
    scope.update(overrides)
    return scope


class NormalizeAndDiffTests(unittest.TestCase):
    def test_normalize_validates_structure(self):
        payload = {
            "ledger": [{"card_id": "A081", "before": "not_started", "after": "in_progress"}],
            "spec": [],
            "review_queue": 2,
        }
        self.assertEqual(
            module.normalize_entries(payload),
            {("ledger", "A081", "not_started", "in_progress")},
        )
        for bad in (
            [],
            {"ledger": [], "spec": []},
            {"ledger": [{"card_id": "A081"}], "spec": [], "review_queue": 0},
            {"ledger": [], "spec": [], "review_queue": "x"},
        ):
            with self.subTest(bad=bad), self.assertRaises(module.GateError):
                module.normalize_entries(bad)

    def test_same_card_transition_change_is_new_drift(self):
        base = {("ledger", "A081", "not_started", "in_progress")}
        same = {("ledger", "A081", "not_started", "in_progress")}
        worse = {("ledger", "A081", "not_started", "implemented")}
        self.assertEqual(module.new_out_of_scope_entries(base, same, ["A144"]), [])
        self.assertEqual(
            module.new_out_of_scope_entries(base, worse, ["A144"]),
            [("ledger", "A081", "not_started", "implemented")],
        )

    def test_spec_and_ledger_field_drift_both_flagged(self):
        base = {("ledger", "A081", "not_started", "in_progress")}
        head = {
            ("ledger", "A081", "not_started", "in_progress"),
            ("spec", "A081", "not_started", "in_progress"),
        }
        self.assertEqual(
            module.new_out_of_scope_entries(base, head, []),
            [("spec", "A081", "not_started", "in_progress")],
        )

    def test_scoped_card_new_drift_is_not_out_of_scope(self):
        head = {("ledger", "A144", "not_started", "in_progress")}
        self.assertEqual(module.new_out_of_scope_entries(set(), head, ["A144"]), [])


class OverrideTests(unittest.TestCase):
    def _body(self, head=HEAD, base=BASE, tracking="Tracking: #1234"):
        return (
            "Agent: t3-integrator | model: gpt-x\n"
            f"Head: {head}\n"
            f"Base: {base}\n"
            "Ledger override: pre-existing A081 drift outside this PR\n"
            f"{tracking}\n"
        )

    def test_validate_requires_exact_head_base_reason_and_tracking(self):
        self.assertTrue(module.validate_override_text(self._body(), HEAD, BASE))
        for body in (
            self._body(head="c" * 40),
            self._body(base="c" * 40),
            self._body().replace("Ledger override: pre-existing A081 drift outside this PR\n", ""),
            self._body(tracking="Tracking: none"),
            "Agent: persistent | model: x\n" + self._body().split("\n", 1)[1],
        ):
            with self.subTest(body=body):
                self.assertFalse(module.validate_override_text(body, HEAD, BASE))

    def test_override_requires_label_authorized_actor_and_current_head(self):
        comments = [{"id": 7, "user": {"login": "t3-bot"}, "body": self._body()}]
        self.assertIsNone(module.find_valid_override([], comments, HEAD, BASE, {"t3-bot"}))
        self.assertIsNone(module.find_valid_override([module.OVERRIDE_LABEL], comments, HEAD, BASE, {"other"}))
        self.assertIsNone(
            module.find_valid_override(
                [module.OVERRIDE_LABEL],
                [{"id": 8, "user": {"login": "someone"}, "body": self._body()}],
                HEAD,
                BASE,
                {"t3-bot"},
            )
        )
        self.assertEqual(
            module.find_valid_override([module.OVERRIDE_LABEL], comments, HEAD, BASE, {"t3-bot"}),
            {"actor": "t3-bot", "comment_id": 7},
        )
        old_head = self._body(head="c" * 40)
        self.assertIsNone(
            module.find_valid_override(
                [module.OVERRIDE_LABEL],
                [{"id": 9, "user": {"login": "t3-bot"}, "body": old_head}],
                HEAD,
                BASE,
                {"t3-bot"},
            )
        )


class EvaluateTests(unittest.TestCase):
    def test_scope_error_and_invalid_scope_fail_closed(self):
        for scope in (_scope(kind="error", error="boom"), {"cards": "bad"}):
            with self.subTest(scope=scope), self.assertRaises(module.GateError):
                module.evaluate(scope, _args())

    def test_cards_clean_drift_and_error(self):
        for rc, expected in ((0, 0), (1, 1), (2, 2), (-9, 2), (3, 2)):
            with self.subTest(rc=rc), mock.patch.object(
                module, "_run_sync_check", return_value=rc
            ) as run:
                result, verdict = module.evaluate(_scope(), _args())
                self.assertEqual(result, expected)
                self.assertEqual(verdict["scoped_rc"], rc)
                run.assert_called_once_with(["A001"], module.ROOT)

    def test_shared_change_uses_normalized_base_head_diff(self):
        scope = _scope(kind="shared", cards=["A144"], shared_paths=["src/engine.rs"])
        base_entries = {("ledger", "A081", "not_started", "in_progress")}
        same_head = set(base_entries)
        worse_head = {("ledger", "A081", "not_started", "implemented")}
        with mock.patch.object(module, "_run_sync_check", return_value=0), \
                mock.patch.object(module, "_report_entries_at", return_value=base_entries), \
                mock.patch.object(module, "_run_report_json", return_value=same_head):
            rc, verdict = module.evaluate(scope, _args())
            self.assertEqual(rc, 0)
            self.assertEqual(verdict["new_out_of_scope"], [])
        with mock.patch.object(module, "_run_sync_check", return_value=0), \
                mock.patch.object(module, "_report_entries_at", return_value=base_entries), \
                mock.patch.object(module, "_run_report_json", return_value=worse_head):
            rc, verdict = module.evaluate(scope, _args())
            self.assertEqual(rc, 1)
            self.assertEqual(
                verdict["new_out_of_scope"],
                [{"kind": "ledger", "card_id": "A081", "before": "not_started", "after": "implemented"}],
            )

    def test_shared_change_fails_closed_when_base_cannot_be_read(self):
        scope = _scope(kind="shared", cards=["A144"], shared_paths=["src/engine.rs"])
        with mock.patch.object(module, "_run_sync_check", return_value=0), \
                mock.patch.object(module, "_report_entries_at", side_effect=module.GateError("no base")):
            with self.assertRaises(module.GateError):
                module.evaluate(scope, _args())


class MainModeTests(unittest.TestCase):
    def _run_main(self, args, rc):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            scope = base / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            summary = base / "summary.md"
            args.scope_json = scope
            args.summary = summary
            out = io.StringIO()
            with mock.patch.object(module, "evaluate", return_value=(rc, {
                "cards": ["A001"],
                "shared_paths": [],
                "base_sha": BASE,
                "head_sha": HEAD,
                "new_out_of_scope": [],
                "scoped_rc": rc,
            })):
                with contextlib.redirect_stdout(out):
                    code = module.main(self._argv(args))
            return code, out.getvalue(), summary.read_text(encoding="utf-8")

    @staticmethod
    def _argv(args):
        argv = [
            "--mode", args.mode,
            "--scope-json", str(args.scope_json),
            "--base-sha", BASE,
            "--head-sha", HEAD,
            "--summary", str(args.summary),
            "--override-actors", args.override_actors or "",
        ]
        if args.repo:
            argv += ["--repo", args.repo, "--pr", str(args.pr)]
        return argv

    def test_report_mode_always_returns_zero_and_marks_result(self):
        code, out, summary = self._run_main(_args(mode="report"), 1)
        self.assertEqual(code, 0)
        self.assertIn("LEDGER_PR_GATE_RESULT mode=report", out)
        self.assertIn("rc=1", out)
        self.assertIn("result rc: 1", summary)

    def test_required_mode_returns_drift(self):
        code, out, _ = self._run_main(_args(mode="required"), 1)
        self.assertEqual(code, 1)
        self.assertIn("LEDGER_PR_GATE_RESULT mode=required", out)

    def test_required_mode_override_validation(self):
        args = _args(mode="required", repo="o/r", pr=3, override_actors="t3-bot")
        with tempfile.TemporaryDirectory() as temp_dir:
            scope = Path(temp_dir) / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            args.scope_json = scope
            args.summary = Path(temp_dir) / "summary.md"
            body = (
                "Agent: t3-integrator | model: gpt-x\n"
                f"Head: {HEAD}\nBase: {BASE}\n"
                "Ledger override: reason\nTracking: #12\n"
            )
            with mock.patch.object(module, "evaluate", return_value=(1, {
                "cards": ["A001"],
                "shared_paths": [],
                "base_sha": BASE,
                "head_sha": HEAD,
                "new_out_of_scope": [],
                "scoped_rc": 1,
            })), mock.patch.object(
                module,
                "fetch_override_context",
                return_value=([module.OVERRIDE_LABEL], [{"id": 1, "user": {"login": "t3-bot"}, "body": body}]),
            ):
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    code = module.main(self._argv(args))
        self.assertEqual(code, 0)
        self.assertIn("rc=3", out.getvalue())
        self.assertIn("override=valid", out.getvalue())

    def test_required_mode_rejects_untrusted_override_comment(self):
        args = _args(mode="required", repo="o/r", pr=3, override_actors="t3-bot")
        with tempfile.TemporaryDirectory() as temp_dir:
            scope = Path(temp_dir) / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            args.scope_json = scope
            args.summary = Path(temp_dir) / "summary.md"
            body = (
                "Agent: t3-integrator | model: gpt-x\n"
                f"Head: {HEAD}\nBase: {BASE}\n"
                "Ledger override: reason\nTracking: #12\n"
            )
            with mock.patch.object(module, "evaluate", return_value=(1, {
                "cards": ["A001"],
                "shared_paths": [],
                "base_sha": BASE,
                "head_sha": HEAD,
                "new_out_of_scope": [],
                "scoped_rc": 1,
            })), mock.patch.object(
                module,
                "fetch_override_context",
                return_value=([module.OVERRIDE_LABEL], [{"id": 1, "user": {"login": "stranger"}, "body": body}]),
            ):
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    code = module.main(self._argv(args))
        self.assertEqual(code, 1)
        self.assertIn("override=invalid", out.getvalue())

    def test_required_mode_invalid_scope_is_error(self):
        args = _args(mode="required")
        with tempfile.TemporaryDirectory() as temp_dir:
            scope = Path(temp_dir) / "scope.json"
            scope.write_text(json.dumps(_scope(kind="error", error="bad")), encoding="utf-8")
            args.scope_json = scope
            args.summary = Path(temp_dir) / "summary.md"
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                code = module.main(self._argv(args))
        self.assertEqual(code, 2)
        self.assertIn("kind=error", out.getvalue())


class WorkflowContractTests(unittest.TestCase):
    def test_dedicated_workflow_runs_for_all_prs_and_uses_exact_sources(self):
        text = (ROOT / ".github" / "workflows" / "ledger-premerge-gate.yml").read_text(encoding="utf-8")
        self.assertIn("  pull_request:", text)
        self.assertNotIn("paths:", text)
        self.assertNotIn("issue_comment:", text)
        self.assertNotIn("edited, labeled", text)
        self.assertIn("ref: ${{ github.sha }}", text)
        self.assertIn("fetch-depth: 1", text)
        self.assertNotIn("fetch-depth: 0", text)
        self.assertIn(
            'git fetch --no-tags --depth=1 origin "$BASE_SHA" "$HEAD_SHA"', text
        )
        self.assertNotIn("refs/pull/", text)
        self.assertIn("--evaluate-head-worktree", text)
        self.assertIn("--require-up-to-date", text)
        self.assertIn("--base-advanced-policy retry", text)
        self.assertIn("--allow-stale-pr-base", text)
        eval_step = text.split("- name: Evaluate ledger pre-merge gate", 1)[1]
        eval_env = eval_step.split("run:", 1)[0]
        self.assertIn("BASE_REF: ${{ steps.identity.outputs.base_ref }}", eval_env)
        self.assertIn("types: [opened, synchronize, reopened]", text)
        self.assertIn("LEDGER_PRE_MERGE_REQUIRED", text)
        self.assertIn(': > "$RUNNER_TEMP/ledger-pr-body.md"', text)
        override = (ROOT / ".github" / "workflows" / "ledger-gate-override.yml").read_text(encoding="utf-8")
        self.assertIn("types: [labeled, unlabeled, edited]", override)
        self.assertIn("checks: write", override)
        self.assertIn("scripts/ledger_override_check.py", override)

    def _check(self, pr_head=HEAD, current_base=BASE, compare=None, expect_error=False):
        pr_meta = {"head": {"sha": pr_head}, "base": {"ref": "main", "sha": BASE}}
        ref = {"sha": current_base}
        compare = compare or {"status": "ahead", "behind_by": 0}
        outputs = [json.dumps(pr_meta), json.dumps(ref), json.dumps(compare)]
        with mock.patch.object(
            module.subprocess, "check_output", side_effect=outputs
        ):
            if expect_error:
                with self.assertRaises(module.GateError):
                    module.check_up_to_date("o/r", 7, BASE, HEAD)
                return None
            return module.check_up_to_date("o/r", 7, BASE, HEAD)

    def test_check_up_to_date_identifies_base_advanced_separately(self):
        self.assertEqual(self._check(), (False, BASE))
        self.assertEqual(
            self._check(compare={"status": "identical", "behind_by": 0}), (False, BASE)
        )
        self.assertEqual(
            self._check(current_base="c" * 40), (True, "c" * 40)
        )

    def test_check_up_to_date_fails_closed_for_stale_or_diverged_pr(self):
        for kwargs in (
            {"pr_head": "c" * 40},
            {"compare": {"status": "diverged", "behind_by": 2}},
            {"compare": {"status": "behind", "behind_by": 1}},
            {"compare": {"status": "ahead", "behind_by": 1}},
        ):
            with self.subTest(**kwargs):
                self._check(**kwargs, expect_error=True)

    def test_retry_requires_non_empty_base_ref(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            scope = base / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            summary = base / "summary.md"
            argv = [
                "--mode", "required", "--scope-json", str(scope),
                "--base-sha", BASE, "--head-sha", HEAD,
                "--summary", str(summary),
                "--require-up-to-date", "--repo", "o/r", "--pr", "7",
                "--base-advanced-policy", "retry",
            ]
            code = module.main(argv)
            self.assertEqual(code, 2)

    def test_refresh_scope_for_retry_tolerates_stale_pr_base_sha(self):
        captured = {}

        def fake_resolve(
            repo,
            pr,
            head_sha,
            base_sha,
            base_ref,
            body_file,
            github_output,
            summary,
            scope_json,
            allow_stale_pr_base=False,
        ):
            captured.update(
                allow_stale_pr_base=allow_stale_pr_base,
                base_sha=base_sha,
                base_ref=base_ref,
            )
            scope_json.write_text(
                json.dumps(_scope(base_sha=base_sha, head_sha=head_sha)), encoding="utf-8"
            )
            return 0

        with mock.patch(
            "scripts.ledger_pr_scope.resolve_github_pr_scope", side_effect=fake_resolve
        ):
            scope = module.refresh_scope_for_retry("o/r", 7, "main", "c" * 40, HEAD)
        self.assertTrue(captured["allow_stale_pr_base"])
        self.assertEqual(captured["base_sha"], "c" * 40)
        self.assertEqual(captured["base_ref"], "main")
        self.assertEqual(scope["base_sha"], "c" * 40)

    def test_retry_evaluates_against_latest_base_when_pr_api_base_lags(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            scope = base / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            summary = base / "summary.md"
            argv = [
                "--mode", "required", "--scope-json", str(scope),
                "--base-sha", BASE, "--base-ref", "main",
                "--head-sha", HEAD, "--summary", str(summary),
                "--require-up-to-date", "--repo", "o/r", "--pr", "7",
                "--base-advanced-policy", "retry",
                "--evaluate-head-worktree",
            ]
            latest_base = "c" * 40
            fetches = [
                ("main", latest_base, "behind", 1, "b" * 40),
                ("main", latest_base, "behind", 1, "b" * 40),
            ]
            captured = {}

            def fake_resolve(
                repo,
                pr,
                head_sha,
                base_sha,
                base_ref,
                body_file,
                github_output,
                summary_path,
                scope_json,
                allow_stale_pr_base=False,
            ):
                captured["allow_stale_pr_base"] = allow_stale_pr_base
                captured["base_sha"] = base_sha
                scope_json.write_text(
                    json.dumps(_scope(base_sha=base_sha, head_sha=head_sha)),
                    encoding="utf-8",
                )
                return 0

            def fake_evaluate(eval_scope, args):
                captured["evaluated_base"] = eval_scope["base_sha"]
                captured["evaluated_head"] = args.evaluate_head_sha
                return 0, dict(eval_scope)

            merge_calls = []

            def fake_synthetic(base_arg, head_arg, merge_base_arg=None):
                merge_calls.append((base_arg, head_arg, merge_base_arg))
                return "d" * 40

            with mock.patch.object(
                module, "fetch_pr_base_state", side_effect=fetches
            ), mock.patch.object(
                module, "create_synthetic_merge_head", side_effect=fake_synthetic
            ), mock.patch(
                "scripts.ledger_pr_scope.resolve_github_pr_scope",
                side_effect=fake_resolve,
            ), mock.patch.object(
                module, "evaluate", side_effect=fake_evaluate
            ):
                code = module.main(argv)
            self.assertEqual(code, 0)
            self.assertTrue(captured["allow_stale_pr_base"])
            self.assertEqual(captured["base_sha"], latest_base)
            self.assertEqual(captured["evaluated_base"], latest_base)
            self.assertEqual(captured["evaluated_head"], "d" * 40)
            self.assertEqual(merge_calls, [(latest_base, HEAD, "b" * 40)])

    def test_base_ref_retarget_is_rejected(self):
        pr_meta = {"head": {"sha": HEAD}, "base": {"ref": "dev", "sha": BASE}}
        with mock.patch.object(
            module.subprocess,
            "check_output",
            return_value=json.dumps(pr_meta),
        ):
            with self.assertRaises(module.GateError):
                module.fetch_pr_base_state("o/r", 7, HEAD, "main")

    def test_retry_fails_closed_when_base_ref_retargets_mid_run(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            scope = base / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            summary = base / "summary.md"
            argv = [
                "--mode", "required", "--scope-json", str(scope),
                "--base-sha", BASE, "--base-ref", "main",
                "--head-sha", HEAD, "--summary", str(summary),
                "--require-up-to-date", "--repo", "o/r", "--pr", "7",
                "--base-advanced-policy", "retry",
            ]
            with mock.patch.object(
                module, "fetch_pr_base_state",
                side_effect=module.GateError("PR base ref changed (dev != main)"),
            ):
                code = module.main(argv)
            self.assertEqual(code, 2)

    def test_base_advanced_retry_uses_latest_base_and_fails_on_limit(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            scope = base / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            summary = base / "summary.md"
            argv = [
                "--mode", "required", "--scope-json", str(scope),
                "--base-sha", BASE, "--base-ref", "main",
                "--head-sha", HEAD, "--summary", str(summary),
                "--require-up-to-date", "--repo", "o/r", "--pr", "7",
                "--base-advanced-policy", "retry",
            ]
            states = [
                ("main", "c" * 40, "behind", 1, "b" * 40),
                ("main", "c" * 40, "behind", 1, "b" * 40),
            ]
            with mock.patch.object(
                module, "fetch_pr_base_state", side_effect=states
            ), mock.patch.object(
                module, "create_synthetic_merge_head", return_value="d" * 40
            ), mock.patch.object(
                module, "refresh_scope_for_retry",
                return_value=_scope(base_sha="c" * 40, head_sha=HEAD),
            ), mock.patch.object(
                module, "evaluate", return_value=(0, _scope(base_sha="c" * 40, head_sha=HEAD))
            ) as evaluate:
                code = module.main(argv)
            self.assertEqual(code, 0)
            evaluate.assert_called_once()
            self.assertEqual(evaluate.call_args.args[0]["base_sha"], "c" * 40)
            sequence = [
                ("main", "c" * 40, "ahead", 0, "b" * 40),
                ("main", "d" * 40, "ahead", 0, "b" * 40),
                ("main", "d" * 40, "ahead", 0, "b" * 40),
                ("main", "c" * 40, "ahead", 0, "b" * 40),
            ] * 2
            with mock.patch.object(
                module, "fetch_pr_base_state", side_effect=sequence
            ), mock.patch.object(
                module, "create_synthetic_merge_head", return_value="e" * 40
            ), mock.patch.object(
                module, "refresh_scope_for_retry",
                return_value=_scope(base_sha="c" * 40, head_sha=HEAD),
            ), mock.patch.object(
                module, "evaluate", return_value=(0, _scope(base_sha="c" * 40, head_sha=HEAD))
            ):
                code = module.main(argv)
            self.assertEqual(code, 2)

    def test_retry_continues_when_scope_sees_base_advance(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            scope = base / "scope.json"
            scope.write_text(json.dumps(_scope()), encoding="utf-8")
            summary = base / "summary.md"
            argv = [
                "--mode", "required", "--scope-json", str(scope),
                "--base-sha", BASE, "--base-ref", "main",
                "--head-sha", HEAD, "--summary", str(summary),
                "--require-up-to-date", "--repo", "o/r", "--pr", "7",
                "--base-advanced-policy", "retry",
            ]
            fetches = [
                ("main", "c" * 40, "behind", 1, "b" * 40),
                ("main", "d" * 40, "behind", 2, "b" * 40),
                ("main", "d" * 40, "behind", 2, "b" * 40),
                ("main", "d" * 40, "behind", 2, "b" * 40),
            ]
            scopes = [
                _scope(kind="error", error="PR base mismatch"),
                _scope(base_sha="d" * 40, head_sha=HEAD),
            ]
            with mock.patch.object(
                module, "fetch_pr_base_state", side_effect=fetches
            ), mock.patch.object(
                module, "create_synthetic_merge_head", return_value="e" * 40
            ), mock.patch.object(
                module, "refresh_scope_for_retry", side_effect=scopes
            ), mock.patch.object(
                module, "evaluate", return_value=(0, _scope(base_sha="d" * 40, head_sha=HEAD))
            ) as evaluate:
                code = module.main(argv)
            self.assertEqual(code, 0)
            evaluate.assert_called_once()



class SyntheticMergeTests(unittest.TestCase):
    def test_merge_tree_creates_clean_synthetic_commit_from_two_tips(self):
        import shutil
        import subprocess

        if shutil.which("git") is None:
            self.skipTest("git not available")
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            def git(*args, input_text=None):
                return subprocess.run(
                    ["git", *args], cwd=root, input=input_text,
                    capture_output=True, text=True, check=True,
                ).stdout.strip()
            try:
                git("init", "-q")
            except subprocess.CalledProcessError:
                self.skipTest("git init unavailable in this environment")
            git("config", "user.email", "test@example.invalid")
            git("config", "user.name", "Test")
            (root / "a.txt").write_text("base\n", encoding="utf-8")
            git("add", "a.txt")
            git("commit", "-q", "-m", "base")
            base = git("rev-parse", "HEAD")
            (root / "a.txt").write_text("head\n", encoding="utf-8")
            git("add", "a.txt")
            git("commit", "-q", "-m", "head")
            head = git("rev-parse", "HEAD")
            git("checkout", "-q", "-b", "base2", base)
            (root / "b.txt").write_text("new base\n", encoding="utf-8")
            git("add", "b.txt")
            git("commit", "-q", "-m", "base2")
            new_base = git("rev-parse", "HEAD")
            old_root = module.ROOT
            try:
                module.ROOT = root
                merge_sha = module.create_synthetic_merge_head(new_base, head)
                tree = git("ls-tree", "-r", "--name-only", merge_sha)
                self.assertIn("a.txt", tree)
                self.assertIn("b.txt", tree)
            finally:
                module.ROOT = old_root

    def test_merge_tree_uses_explicit_merge_base_for_shallow_commits(self):
        import shutil
        import subprocess

        if shutil.which("git") is None:
            self.skipTest("git not available")
        with tempfile.TemporaryDirectory() as temp_dir:
            root = Path(temp_dir)
            origin = root / "origin"
            origin.mkdir()

            def git(cwd, *args, input_text=None):
                return subprocess.run(
                    ["git", *args], cwd=cwd, input=input_text,
                    capture_output=True, text=True, check=True,
                ).stdout.strip()

            try:
                git(origin, "init", "-q")
            except subprocess.CalledProcessError:
                self.skipTest("git init unavailable in this environment")
            git(origin, "config", "user.email", "test@example.invalid")
            git(origin, "config", "user.name", "Test")
            (origin / "a.txt").write_text("base\n", encoding="utf-8")
            git(origin, "add", "a.txt")
            git(origin, "commit", "-q", "-m", "base")
            merge_base = git(origin, "rev-parse", "HEAD")
            git(origin, "checkout", "-q", "-b", "feature")
            (origin / "a.txt").write_text("head\n", encoding="utf-8")
            git(origin, "commit", "-q", "-am", "head")
            head = git(origin, "rev-parse", "HEAD")
            git(origin, "checkout", "-q", "-")
            git(origin, "checkout", "-q", "-b", "base2")
            (origin / "b.txt").write_text("new base\n", encoding="utf-8")
            git(origin, "add", "b.txt")
            git(origin, "commit", "-q", "-m", "base2")
            new_base = git(origin, "rev-parse", "HEAD")
            expected_tree = git(
                origin, "merge-tree", "--write-tree", "--no-messages", new_base, head
            )
            shallow = root / "shallow"
            shallow.mkdir()
            git(shallow, "init", "-q")
            git(shallow, "remote", "add", "origin", str(origin))
            git(
                shallow, "fetch", "--no-tags", "--depth=1", "origin",
                new_base, head, merge_base,
            )
            old_root = module.ROOT
            try:
                module.ROOT = shallow
                merge_sha = module.create_synthetic_merge_head(new_base, head, merge_base)
                tree = git(shallow, "ls-tree", "-r", "--name-only", merge_sha)
                self.assertIn("a.txt", tree)
                self.assertIn("b.txt", tree)
                self.assertEqual(git(shallow, "rev-parse", f"{merge_sha}^{{tree}}"), expected_tree)
            finally:
                module.ROOT = old_root


if __name__ == "__main__":
    unittest.main()
