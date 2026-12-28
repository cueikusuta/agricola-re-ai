import unittest
from unittest import mock

from scripts import ledger_override_check as module

HEAD = "a" * 40
BASE = "b" * 40


def _override_comment():
    return {
        "id": 1,
        "user": {"login": "cueikusuta"},
        "body": (
            "Agent: t3-integrator | model: unverified\n"
            "Ledger override: reason\n"
            f"Head: {HEAD}\n"
            f"Base: {BASE}\n"
            "Tracking: #0\n"
        ),
    }


class ReconcileTests(unittest.TestCase):
    def _run(self, *, labels, comments, runs, allowed={"cueikusuta"}):
        with mock.patch.object(
            module,
            "_gh_json",
            side_effect=[
                {"headRefOid": HEAD, "baseRefOid": BASE},
            ],
        ), mock.patch.object(
            module, "fetch_override_context", return_value=(labels, comments)
        ), mock.patch.object(
            module, "list_check_runs", return_value=runs
        ), mock.patch.object(
            module, "create_check_run"
        ) as create:
            result = module.reconcile("o/r", 7, allowed)
        return result, create

    def test_valid_override_creates_required_success_on_head(self):
        result, create = self._run(
            labels=["ledger-sync:override"],
            comments=[_override_comment()],
            runs=[],
        )
        self.assertEqual(result["action"], "success")
        create.assert_called_once()
        args = create.call_args.args
        self.assertEqual(args[0], "o/r")
        self.assertEqual(args[1], HEAD)
        self.assertEqual(args[2], "success")
        self.assertEqual(args[3], module.OVERRIDE_TITLE)

    def test_override_without_label_or_actor_is_not_success(self):
        for labels, comments, allowed in (
            ([], [_override_comment()], {"cueikusuta"}),
            (["ledger-sync:override"], [_override_comment()], {"someone"}),
            (["ledger-sync:override"], [], {"cueikusuta"}),
        ):
            with self.subTest(labels=labels, allowed=allowed):
                result, create = self._run(
                    labels=labels, comments=comments, runs=[], allowed=allowed
                )
                self.assertEqual(result["action"], "noop")
                create.assert_not_called()

    def test_removed_override_invalidates_previous_override_success(self):
        runs = [
            {
                "id": 10,
                "name": module.CHECK_NAME,
                "conclusion": "success",
                "output": {"title": module.OVERRIDE_TITLE},
            }
        ]
        result, create = self._run(
            labels=[],
            comments=[_override_comment()],
            runs=runs,
        )
        self.assertEqual(result["action"], "invalidate")
        create.assert_called_once()
        self.assertEqual(create.call_args.args[2], "failure")

    def test_removed_override_does_not_touch_a_regular_gate_success(self):
        runs = [
            {
                "id": 10,
                "name": module.CHECK_NAME,
                "conclusion": "success",
                "output": {"title": "LEDGER_PRE_MERGE_GATE rc=0"},
            }
        ]
        result, create = self._run(
            labels=[],
            comments=[],
            runs=runs,
        )
        self.assertEqual(result["action"], "noop")
        create.assert_not_called()


if __name__ == "__main__":
    unittest.main()
