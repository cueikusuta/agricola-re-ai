import unittest
from pathlib import Path
from unittest import mock

from scripts import ledger_override_check as module

HEAD = "a" * 40
BASE = "b" * 40
NEW_HEAD = "c" * 40


def marker(rc=0, override="none", head=HEAD, base=BASE, mode="required"):
    return (
        f"LEDGER_PR_GATE_RESULT mode={mode} kind=cards cards=- rc={rc} "
        f"base_sha={base} head_sha={head} override={override}"
    )


class GateResultTests(unittest.TestCase):
    def test_success_requires_exit_zero_and_matching_marker(self):
        self.assertEqual(
            module.resolve_gate_result(0, 0, marker(0), HEAD, BASE), (0, "")
        )
        self.assertEqual(
            module.resolve_gate_result(
                0, 0, marker(3, "valid"), HEAD, BASE
            ),
            (3, ""),
        )

    def test_process_failure_never_becomes_success(self):
        rc, reason = module.resolve_gate_result(0, 1, marker(0), HEAD, BASE)
        self.assertEqual(rc, 1)
        self.assertTrue(reason)
        for scope_rc, gate_exit_rc, out in (
            (0, 3, marker(0)),
            (0, 3, ""),
            (0, 3, marker(3, "valid")),
            (3, 0, marker(3, "valid")),
            (3, 0, ""),
            (0, 127, marker(0)),
            (0, -9, marker(0)),
        ):
            with self.subTest(scope_rc=scope_rc, gate_exit_rc=gate_exit_rc, out=out):
                rc, reason = module.resolve_gate_result(
                    scope_rc, gate_exit_rc, out, HEAD, BASE
                )
                self.assertEqual(rc, 2)
                self.assertTrue(reason)

    def test_missing_multiple_or_mismatched_marker_is_error(self):
        cases = (
            "",
            marker(0) + "\n" + marker(0),
            marker(0, head=NEW_HEAD),
            marker(0, base=NEW_HEAD),
            marker(3, "none"),
            marker(0, "valid"),
            marker(0, mode="report"),
        )
        for text in cases:
            with self.subTest(text=text):
                rc, reason = module.resolve_gate_result(0, 0, text, HEAD, BASE)
                self.assertEqual(rc, 2)
                self.assertTrue(reason)


class PublishTests(unittest.TestCase):
    def _identity(self, **overrides):
        view = {"headRefOid": HEAD, "baseRefOid": BASE, "baseRefName": "main"}
        view.update(overrides)
        return view, {"object": {"sha": view["baseRefOid"]}}

    def _publish(self, view, ref, scope_rc=0, gate_exit_rc=0, out=None):
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            result = module.publish(
                "o/r",
                7,
                scope_rc,
                gate_exit_rc,
                marker(0) if out is None else out,
                "summary",
                HEAD,
                BASE,
                "main",
            )
        return result, create

    def test_publish_verifies_identity_and_uses_evaluated_head(self):
        view, ref = self._identity()
        result, create = self._publish(view, ref)
        self.assertEqual(result["action"], "success")
        create.assert_called_once()
        self.assertEqual(create.call_args.args[1], HEAD)
        self.assertEqual(create.call_args.args[2], 0)

    def test_publish_records_failure_on_evaluated_head_when_head_changed(self):
        view, ref = self._identity(headRefOid=NEW_HEAD)
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            with self.assertRaises(module.IdentityError):
                module.publish(
                    "o/r", 7, 0, 0, marker(0), "summary", HEAD, BASE, "main"
                )
        create.assert_called_once()
        self.assertEqual(create.call_args.args[1], HEAD)
        self.assertEqual(create.call_args.args[2], 2)

    def test_publish_records_failure_when_base_advanced(self):
        view, ref = self._identity()
        ref = {"object": {"sha": NEW_HEAD}}
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            with self.assertRaises(module.IdentityError):
                module.publish(
                    "o/r", 7, 0, 0, marker(0), "summary", HEAD, BASE, "main"
                )
        create.assert_called_once()
        self.assertEqual(create.call_args.args[2], 2)

    def test_publish_unknown_exit3_with_fake_valid_marker_writes_failure(self):
        view, ref = self._identity()
        with mock.patch.object(
            module, "_gh_json", side_effect=[view, ref]
        ), mock.patch.object(module, "create_check_run") as create:
            result = module.publish(
                "o/r",
                7,
                0,
                3,
                marker(3, "valid"),
                "summary",
                HEAD,
                BASE,
                "main",
            )
        self.assertEqual(result["action"], "failure")
        create.assert_called_once()
        self.assertEqual(create.call_args.args[1], HEAD)
        self.assertEqual(create.call_args.args[2], 2)

    def test_publish_fails_closed_on_api_error_without_success(self):
        with mock.patch.object(
            module, "_gh_json", side_effect=RuntimeError("api")
        ), mock.patch.object(module, "create_check_run") as create:
            with self.assertRaises(RuntimeError):
                module.publish(
                    "o/r", 7, 0, 0, marker(0), "summary", HEAD, BASE, "main"
                )
        create.assert_called_once()
        self.assertEqual(create.call_args.args[2], 2)


class WorkflowContractTests(unittest.TestCase):
    def test_workflow_contract(self):
        root = Path(__file__).resolve().parents[1]
        text = (
            root / ".github" / "workflows" / "ledger-gate-override.yml"
        ).read_text(encoding="utf-8")
        self.assertIn("python3 scripts/ledger_pr_scope.py", text)
        self.assertIn("python3 scripts/ledger_premerge_gate.py", text)
        self.assertIn("--scope-rc \"$scope_rc\"", text)
        self.assertIn("--gate-exit-rc \"$gate_exit_rc\"", text)
        self.assertIn("--base-advanced-policy fail", text)
        self.assertIn("ref: ${{ github.sha }}", text)
        self.assertIn("fetch-depth: 1", text)
        self.assertNotIn("fetch-depth: 0", text)
        self.assertIn(
            'git fetch --no-tags --depth=1 origin "$BASE_SHA" "$HEAD_SHA"', text
        )
        self.assertNotIn("refs/pull/", text)
        self.assertIn("--gate-output \"$RUNNER_TEMP/ledger-gate.out\"", text)
        self.assertIn("--head-sha \"$HEAD_SHA\"", text)
        self.assertIn("--base-sha \"$BASE_SHA\"", text)
        self.assertIn("--base-ref \"$BASE_REF\"", text)
        self.assertIn("rc=0\n          python3 scripts/ledger_pr_scope.py", text)
        self.assertIn("LEDGER_GATE_MODE: required", text)
        self.assertIn("vars.LEDGER_PRE_MERGE_REQUIRED == 'true'", text)
        self.assertIn(
            "LEDGER_PR_GATE_RESULT",
            (root / "scripts" / "ledger_override_check.py").read_text(encoding="utf-8"),
        )
        self.assertIn("checks: write", text)
        self.assertIn("types: [labeled, unlabeled, edited]", text)
        self.assertIn("github.event.changes.base != null", text)
        self.assertIn("    concurrency:", text)
        self.assertNotIn("\nconcurrency:", text)


if __name__ == "__main__":
    unittest.main()
