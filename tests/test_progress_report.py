import contextlib
from datetime import date
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts import progress_report as report


def pr(number, **extra):
    row = dict(number=number, title=f"pr {number}", isDraft=False, mergeStateStatus="CLEAN",
               labels=[], body="", reviewDecision="", statusCheckRollup=[])
    row.update(extra)
    return row


def issue(number, labels=(), **extra):
    row = dict(number=number, title=f"issue {number}",
               labels=[{"name": name} for name in labels])
    row.update(extra)
    return row


class ClassificationTests(unittest.TestCase):
    def test_pull_request_kinds_and_conflicts(self):
        rows = [
            pr(1, mergeStateStatus="DIRTY"),
            pr(2, body="Fixes #10", statusCheckRollup=[{"conclusion": "FAILURE"}]),
            pr(3, reviewDecision="CHANGES_REQUESTED"),
            pr(4, isDraft=True),
            pr(5, labels=[{"name": "atelier:hold"}], mergeStateStatus="DIRTY"),
            pr(6, labels=[{"name": "atelier:rebuild"}]),
            pr(7, body="Supersedes #8"),
            pr(8),
            pr(9, labels=[{"name": "atelier:needs-decision"}]),
            pr(10, statusCheckRollup=[{"conclusion": "SUCCESS"}]),
        ]
        result = report.classify_pull_requests(rows)
        self.assertEqual(result["counts"], dict(
            active=3, ci_fix=1, changes_requested=1, draft=1, hold=2,
            replacement_found=1, needs_decision=1))
        self.assertEqual(result["actionable"], 5)
        self.assertEqual(result["dirty_total"], 2)
        self.assertEqual(result["dirty_by_kind"]["active"], 1)
        self.assertEqual(result["dirty_by_kind"]["hold"], 1)
        self.assertEqual(result["rebuild"], 1)
        self.assertEqual(result["superseded"], {"8": [7]})
        self.assertEqual(result["numbers"]["active"], [10, 7, 1])

    def test_issue_kinds_priority(self):
        open_prs = [pr(100, body="Closes #1\nFixes #2")]
        rows = [
            issue(1, ["atelier:ready"]),
            issue(2, ["atelier:external"]),
            issue(3, ["atelier:external", "atelier:hold"]),
            issue(4, ["atelier:in-progress"]),
            issue(5, ["atelier:hold", "atelier:needs-spec"]),
            issue(6, ["atelier:needs-spec"]),
            issue(7, ["atelier:needs-decision"]),
            issue(8, ["atelier:failed"]),
            issue(9, ["atelier:ready"]),
            issue(10, []),
            issue(11, ["atelier:tier-2"]),
        ]
        result = report.classify_issues(rows, open_prs)
        self.assertEqual(result["total"], 11)
        self.assertEqual(result["linked_by_open_pr"], 2)
        self.assertEqual(result["counts"], dict(
            has_open_pr=2, ready=1, in_progress=1, needs_spec=1, needs_decision=1,
            failed=1, hold=1, external=1, unlabeled=1, other=1))


class MergeStateTests(unittest.TestCase):
    def test_unknown_merge_state_is_counted_separately_from_dirty(self):
        rows = [pr(1, mergeStateStatus="UNKNOWN"), pr(2, mergeStateStatus="DIRTY"),
                pr(3, mergeStateStatus="")]
        result = report.classify_pull_requests(rows)
        self.assertEqual(result["dirty_total"], 1)
        self.assertEqual(result["merge_state_unknown"], 2)

    def test_refresh_merge_states_requeries_unknown_via_graphql(self):
        rows = [pr(1, mergeStateStatus="UNKNOWN"), pr(2, mergeStateStatus="DIRTY"),
                pr(3, mergeStateStatus="")]
        calls = []

        def fake(*args):
            calls.append(args)
            if args[:2] == ("repo", "view"):
                return {"nameWithOwner": "cueikusuta/agricola-re-ai"}
            if args[:2] == ("api", "graphql"):
                return {"data": {"repository": {
                    "p1": {"number": 1, "mergeStateStatus": "CLEAN"},
                    "p3": {"number": 3, "mergeStateStatus": "UNKNOWN"}}}}
            raise AssertionError(args)

        with patch.object(report, "gh_json", side_effect=fake):
            resolved = report.refresh_merge_states(rows)
        self.assertEqual(resolved, 1)
        self.assertEqual(rows[0]["mergeStateStatus"], "CLEAN")
        self.assertEqual(rows[1]["mergeStateStatus"], "DIRTY")
        self.assertEqual(rows[2]["mergeStateStatus"], "")
        query_arg = calls[-1][calls[-1].index("-f") + 1]
        self.assertIn("pullRequest(number: 1)", query_arg)
        self.assertIn("pullRequest(number: 3)", query_arg)
        self.assertNotIn("pullRequest(number: 2)", query_arg)

    def test_refresh_merge_states_skips_query_when_all_known(self):
        rows = [pr(1, mergeStateStatus="CLEAN"), pr(2, mergeStateStatus="DIRTY")]
        with patch.object(report, "gh_json") as gh:
            self.assertEqual(report.refresh_merge_states(rows), 0)
        gh.assert_not_called()


class FlowAndCiTests(unittest.TestCase):
    def test_flow_per_day_and_latency(self):
        merged = [
            dict(createdAt="2026-12-19T10:00:00Z", mergedAt="2026-12-20T10:00:00Z"),
            dict(createdAt="2026-12-20T10:00:00Z", mergedAt="2026-12-20T12:00:00Z"),
            dict(createdAt="2026-12-21T00:00:00Z", mergedAt="2026-12-22T06:00:00Z"),
            dict(createdAt="2026-12-18T00:00:00Z", mergedAt="2026-12-18T01:00:00Z"),
        ]
        result = report.flow_metrics(merged, date(2026, 12, 20), date(2026, 12, 22))
        self.assertEqual(result["total"], 3)
        self.assertEqual(result["per_day"], {"2026-12-20": 2, "2026-12-21": 0, "2026-12-22": 1})
        self.assertEqual(result["median_hours"], 24.0)
        self.assertEqual(result["per_day_mean"], 1.0)

    def test_ci_summary_and_failed_jobs(self):
        runs = [
            dict(conclusion="success", startedAt="2026-12-20T00:00:00Z",
                 updatedAt="2026-12-20T00:02:00Z"),
            dict(conclusion="success", startedAt="2026-12-20T01:00:00Z",
                 updatedAt="2026-12-20T01:04:00Z"),
            dict(conclusion="failure", startedAt="2026-12-20T02:00:00Z",
                 updatedAt="2026-12-20T02:02:00Z"),
            dict(conclusion="cancelled", startedAt="2026-12-20T03:00:00Z",
                 updatedAt="2026-12-20T03:01:00Z"),
            dict(conclusion=None, startedAt="2026-12-20T04:00:00Z", updatedAt=None),
        ]
        result = report.ci_metrics(runs, {"3": ["rustfmt & clippy", "cargo test"],
                                          "4": ["rustfmt & clippy"]})
        self.assertEqual(result["conclusions"],
                         {"success": 2, "failure": 1, "cancelled": 1, "in_progress": 1})
        self.assertEqual(result["median_seconds"], 120)
        self.assertEqual(result["success_median_seconds"], 180)
        self.assertEqual(result["failure_jobs"],
                         {"rustfmt & clippy": 2, "cargo test": 1})
        self.assertFalse(result["capped"])

    def test_gate_prefers_completed_run(self):
        runs = [
            dict(conclusion="cancelled", createdAt="2026-12-26T01:00:00Z", url="u3"),
            dict(conclusion="action_required", createdAt="2026-12-26T00:00:00Z", url="u2"),
            dict(conclusion="success", createdAt="2026-12-25T23:00:00Z", url="u1"),
        ]
        gate = report.summarize_gate(runs)
        self.assertEqual(gate["latest"]["conclusion"], "success")
        self.assertEqual(gate["latest"]["url"], "u1")
        self.assertEqual(gate["success"], 1)


class CardTests(unittest.TestCase):
    def test_crosstab_and_drift(self):
        pairs = [
            ("not_started", "not_started"),
            ("not_started", "tested"),
            ("not_started", "implemented"),
            ("in_progress", "tested"),
            ("implemented", "implemented"),
            ("tested", "tested"),
            ("tested", "no_spec"),
        ]
        result = report.card_crosstab(pairs)
        self.assertEqual(result["total"], 7)
        self.assertEqual(result["drift_ahead"], 3)
        self.assertEqual(result["drift_behind"], 0)
        self.assertEqual(result["unknown"], 1)
        self.assertEqual(result["crosstab"]["not_started"],
                         {"not_started": 1, "in_progress": 0, "implemented": 1, "tested": 1})
        self.assertEqual(result["ledger"],
                         {"not_started": 3, "in_progress": 1, "implemented": 1, "tested": 1})
        self.assertEqual(result["certified"],
                         {"not_started": 1, "in_progress": 0, "implemented": 2, "tested": 3})


class MainTests(unittest.TestCase):
    def raw(self):
        return {
            "collected_at": "2026-12-26T00:00:00Z",
            "open_pull_requests": [
                pr(1), pr(2, isDraft=True), pr(3, mergeStateStatus="DIRTY")],
            "merged_pull_requests": [
                dict(number=4, createdAt="2026-12-25T00:00:00Z",
                     mergedAt="2026-12-25T01:00:00Z")],
            "issues": [issue(1, ["atelier:ready"]), issue(2, ["atelier:hold"])],
            "ci_runs": [dict(databaseId=1, conclusion="success",
                             startedAt="2026-12-25T00:00:00Z",
                             updatedAt="2026-12-25T00:04:00Z")],
            "ci_failed_jobs": {},
            "gates": {
                "g0": [dict(conclusion="success", createdAt="2026-12-25T20:00:00Z",
                            url="https://example.test/run/1")],
                "mode_verification": [],
                "g1_issues": [dict(number=221, state="open",
                                   labels=["atelier:hold"], title="G1a")],
            },
            "cards": report.card_crosstab([("tested", "tested")]),
        }

    def test_offline_markdown_and_json(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "raw.json"
            path.write_text(json.dumps(self.raw()), encoding="utf-8")
            out = io.StringIO()
            with patch.object(report, "gh_json") as gh, contextlib.redirect_stdout(out):
                report.main(["--input", str(path), "--since", "2026-12-20",
                             "--until", "2026-12-26"])
            gh.assert_not_called()
            text = out.getvalue()
            for heading in ("## PR", "## 流量", "## CI", "## Issue", "## カード", "## AI/評価ゲート"):
                self.assertIn(heading, text)
            self.assertIn("active（レビュー待ち・着手可） | 2", text)
            self.assertIn("G1 Issue #221", text)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                report.main(["--input", str(path), "--since", "2026-12-25",
                             "--until", "2026-12-26", "--json"])
            data = json.loads(out.getvalue())
            self.assertEqual(data["window"], {"since": "2026-12-25", "until": "2026-12-26"})
            self.assertEqual(data["flow"]["total"], 1)
            self.assertEqual(data["ci"]["median_seconds"], 240)

    def test_markdown_flags_unmeasurable_merge_state(self):
        raw = self.raw()
        raw["open_pull_requests"] = [pr(1, mergeStateStatus="UNKNOWN")]
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "raw.json"
            path.write_text(json.dumps(raw), encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                report.main(["--input", str(path), "--since", "2026-12-20",
                             "--until", "2026-12-26"])
        text = out.getvalue()
        self.assertIn("計測不能", text)
        self.assertIn("UNKNOWN の PR が 1 件", text)

    def test_resolve_window(self):
        now = report.parse_time("2026-12-26T02:00:00Z")
        args = report.argparse.Namespace(days=7, since=None, until=None)
        self.assertEqual(report.resolve_window(args, now),
                         (date(2026, 12, 20), date(2026, 12, 26)))
        args = report.argparse.Namespace(days=7, since="2026-12-01", until="2026-12-05")
        self.assertEqual(report.resolve_window(args, now),
                         (date(2026, 12, 1), date(2026, 12, 5)))
        bad = report.argparse.Namespace(days=7, since="2026-12-10", until="2026-12-05")
        with self.assertRaises(ValueError):
            report.resolve_window(bad, now)

    def test_collect_is_read_only_and_filters_failed_jobs(self):
        commands = []
        open_prs = [pr(1, body="Closes #5")]
        merged = [dict(number=2)]
        issues = [issue(5, ["atelier:ready"])]
        ci_runs = [
            dict(databaseId=11, conclusion="failure"),
            dict(databaseId=12, conclusion="success"),
            dict(databaseId=13, conclusion="failure"),
        ]
        pages = [{"jobs": [
            {"name": "rustfmt & clippy", "conclusion": "failure"},
            {"name": "cargo test", "conclusion": "success"},
        ]}]

        def fake(*args):
            commands.append(args)
            if args[:2] == ("pr", "list"):
                return open_prs if args[args.index("--state") + 1] == "open" else merged
            if args[:2] == ("issue", "list"):
                return issues
            if args[:2] == ("run", "list"):
                workflow = args[args.index("--workflow") + 1]
                if workflow == "ci.yml":
                    return ci_runs
                return [dict(conclusion="success", createdAt="2026-12-25T20:00:00Z",
                             url="https://example.test/" + workflow)]
            if args[0] == "api" and "/jobs" in args[1]:
                return pages
            if args[0] == "api" and args[1].startswith("repos/{owner}/{repo}/issues/"):
                return {"state": "open", "labels": [{"name": "atelier:hold"}], "title": "G1"}
            raise AssertionError(args)

        with patch.object(report, "gh_json", side_effect=fake), \
                patch.object(report, "card_summary", return_value=report.card_crosstab([])):
            raw = report.collect(date(2026, 12, 20), date(2026, 12, 26), failure_samples=1)

        self.assertEqual(raw["ci_failed_jobs"], {"11": ["rustfmt & clippy"]})
        self.assertEqual([i["number"] for i in raw["gates"]["g1_issues"]], [221, 222])
        for args in commands:
            self.assertIn(args[0], {"pr", "issue", "run", "api"})
            self.assertNotIn("--method", args)
            self.assertFalse(any(arg in ("-f", "-F", "--field") for arg in args), args)
        merged_call = next(args for args in commands if "--state" in args
                           and args[args.index("--state") + 1] == "merged")
        self.assertIn("merged:2026-12-20..2026-12-26", merged_call)


if __name__ == "__main__":
    unittest.main()
