from datetime import datetime, timezone
import json
import unittest
from unittest import mock

from scripts import open_pr_health as mod


NOW = datetime(2026, 12, 27, 3, 17, tzinfo=timezone.utc)


def check(name="CI required", conclusion="SUCCESS", status="COMPLETED"):
    return {"name": name, "conclusion": conclusion, "status": status}


def pr(number=1, *, draft=False, ci="SUCCESS", review_decision="", body_comment="",
       mergeable="MERGEABLE", merge_state="CLEAN", created="2026-12-26T15:00:00Z"):
    checks = [check(conclusion=ci)] if ci is not None else []
    return {
        "number": number,
        "title": f"PR {number}",
        "isDraft": draft,
        "mergeable": mergeable,
        "mergeStateStatus": merge_state,
        "reviewDecision": review_decision,
        "labels": [{"name": "atelier:tier-2"}],
        "headRefOid": "abc123",
        "createdAt": created,
        "updatedAt": created,
        "author": {"login": "cueikusuta"},
        "files": [{"path": "src/web.rs", "additions": 10, "deletions": 2}],
        "statusCheckRollup": checks,
        "reviews": [],
        "comments": [{"createdAt": created, "body": body_comment}] if body_comment else [],
    }


class OpenPrHealthTests(unittest.TestCase):
    def test_classify_ci_states(self):
        self.assertEqual(mod.classify_ci([]), "no_checks")
        self.assertEqual(mod.classify_ci([check()]), "green")
        self.assertEqual(mod.classify_ci([check(conclusion="FAILURE")]), "failing")
        self.assertEqual(mod.classify_ci([check(conclusion="CANCELLED")]), "failing")
        self.assertEqual(mod.classify_ci([check(status="IN_PROGRESS", conclusion="")]), "pending")
        self.assertEqual(
            mod.classify_ci([check(name="other"), check(name="CI required", conclusion="SKIPPED")]),
            "other",
        )

    def test_review_verdict_uses_decisions_and_comments(self):
        self.assertEqual(mod.review_verdict(pr(review_decision="APPROVED")), "pass")
        self.assertEqual(mod.review_verdict(pr(review_decision="CHANGES_REQUESTED")), "fail")
        self.assertEqual(mod.review_verdict(pr(body_comment="## 独立レビュー判定\n- 判定: 合格")), "pass")
        self.assertEqual(mod.review_verdict(pr(body_comment="## 独立レビュー判定\n- 判定: 不合格")), "fail")
        self.assertEqual(
            mod.review_verdict(pr(body_comment='<!-- atelier:review {"verdict":"approve"} -->')),
            "pass",
        )
        latest = pr(
            body_comment="## 独立レビュー判定\n- 判定: 不合格",
        )
        latest["comments"].append(
            {"createdAt": "2026-12-27T00:00:00Z", "body": "再レビュー判定: 合格"}
        )
        self.assertEqual(mod.review_verdict(latest), "pass")

    def test_age_and_diff_stats(self):
        self.assertEqual(mod.age_days("2026-12-26T15:00:00Z", NOW), 0.5)
        self.assertEqual(
            mod.diff_stats([{"additions": 3, "deletions": 1}, {"additions": 4}]),
            {"changed_files": 2, "additions": 7, "deletions": 1},
        )

    def test_build_report_classifies_ready_candidates(self):
        raw = [
            pr(10, body_comment="判定: 合格"),
            pr(11, draft=True, body_comment="判定: 合格"),
            pr(12, body_comment="判定: 不合格"),
            pr(13, merge_state="DIRTY", mergeable="CONFLICTING", body_comment="判定: 合格"),
            pr(14, ci="FAILURE"),
        ]
        report = mod.build_report(raw, now=NOW)
        summary = report["summary"]
        self.assertEqual(summary["total"], 5)
        self.assertEqual(summary["drafts"], 1)
        self.assertEqual(summary["ready_clean"], [10])
        self.assertEqual(summary["draft_ready_clean"], [11])
        self.assertEqual(summary["pass_conflicting"], [13])
        self.assertEqual(summary["failing"], [14])
        self.assertEqual(summary["ci"]["green"], 4)

    def test_render_markdown_has_sections_and_titles(self):
        report = mod.build_report([pr(10, body_comment="判定: 合格")], now=NOW)
        text = mod.render_markdown(report, NOW)
        self.assertIn("# Open PR health", text)
        self.assertIn("total: 1", text)
        self.assertIn("## Pass + CI green + clean (non-draft)", text)
        self.assertIn("#10", text)
        self.assertIn("PR 10", text)
        self.assertIn("(none)", text)

    def test_main_json_uses_collected_prs(self):
        with mock.patch.object(mod, "collect_open_prs", return_value=[pr(10, body_comment="判定: 合格")]):
            with mock.patch("sys.stdout") as out:
                with mock.patch("builtins.print") as printed:
                    rc = mod.main(["--json", "--now", "2026-12-27T03:17:00Z"])
        self.assertEqual(rc, 0)
        payload = json.loads(printed.call_args.args[0])
        self.assertEqual(payload["summary"]["ready_clean"], [10])
        out.write.assert_not_called()


if __name__ == "__main__":
    unittest.main()
