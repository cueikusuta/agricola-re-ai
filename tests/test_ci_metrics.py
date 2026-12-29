from contextlib import redirect_stdout
from datetime import datetime, timedelta, timezone
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts import ci_metrics as metrics

BASE = datetime(2026, 12, 27, 0, 0, tzinfo=timezone.utc)


def stamp(minutes: float) -> str:
    return metrics.iso(BASE + timedelta(minutes=minutes))


def run(
    workflow="Rust CI",
    path=".github/workflows/ci.yml",
    conclusion="success",
    start=0.0,
    minutes=10.0,
    *,
    event="pull_request",
    actor="cueikusuta",
    triggering_actor=None,
    sha="a" * 40,
    prs=(),
    run_id=None,
):
    return {
        "id": run_id if run_id is not None else f"{workflow}-{start}",
        "workflow": workflow,
        "path": path,
        "workflow_id": 1,
        "event": event,
        "status": "completed" if conclusion else "in_progress",
        "conclusion": conclusion,
        "run_attempt": 1,
        "created_at": stamp(start),
        "run_started_at": stamp(start),
        "updated_at": stamp(start + minutes),
        "head_branch": "feature/x",
        "head_sha": sha,
        "actor": actor,
        "triggering_actor": triggering_actor if triggering_actor is not None else actor,
        "html_url": "https://example.invalid/run",
        "pr_numbers": list(prs),
    }


class NormalizeRunTests(unittest.TestCase):
    def test_normalize_run_extracts_core_fields(self):
        raw = {
            "id": 42,
            "name": "Rust CI",
            "path": ".github/workflows/ci.yml",
            "workflow_id": 406740798,
            "event": "pull_request",
            "status": "completed",
            "conclusion": "failure",
            "run_attempt": 1,
            "created_at": "2026-12-27T00:00:00Z",
            "run_started_at": "2026-12-27T00:00:10Z",
            "updated_at": "2026-12-27T00:05:10Z",
            "head_branch": "feat/x",
            "head_sha": "b" * 40,
            "actor": {"login": "github-actions[bot]"},
            "triggering_actor": {"login": "github-actions[bot]"},
            "html_url": "https://github.com/cueikusuta/agricola-re-ai/actions/runs/42",
            "pull_requests": [{"number": 4160}, {"number": 4160}],
        }
        norm = metrics.normalize_run(raw)
        self.assertEqual(norm["workflow"], "Rust CI")
        self.assertEqual(norm["conclusion"], "failure")
        self.assertEqual(norm["triggering_actor"], "github-actions[bot]")
        self.assertEqual(norm["pr_numbers"], [4160])
        self.assertTrue(metrics.is_bot_origin(norm))
        self.assertEqual(metrics.run_minutes(norm), 5.0)

    def test_bot_origin_falls_back_to_actor_and_handles_people(self):
        self.assertTrue(metrics.is_bot_origin({"triggering_actor": "", "actor": "capy-ai[bot]"}))
        self.assertFalse(metrics.is_bot_origin({"triggering_actor": "cueikusuta", "actor": "cueikusuta"}))
        self.assertFalse(metrics.is_bot_origin({}))

    def test_duration_is_none_until_completed(self):
        pending = run(conclusion="", minutes=5.0)
        self.assertFalse(metrics.is_completed(pending))
        self.assertIsNone(metrics.run_minutes(pending))


class WorkflowSummaryTests(unittest.TestCase):
    def test_counts_rates_and_minutes_per_workflow(self):
        runs = [
            run(conclusion="success", start=0, minutes=10),
            run(conclusion="failure", start=20, minutes=6),
            run(conclusion="timed_out", start=40, minutes=4),
            run(conclusion="cancelled", start=60, minutes=2),
            run(conclusion="skipped", start=80, minutes=0),
            run(conclusion="", start=90, minutes=3),
            run(
                workflow="Script test suites",
                path=".github/workflows/script-tests.yml",
                conclusion="success",
                start=0,
                minutes=4,
                triggering_actor="github-actions[bot]",
                prs=(4160,),
            ),
        ]
        rows = {row["workflow"]: row for row in metrics.workflow_summary(runs)}
        rust = rows["Rust CI"]
        self.assertEqual(rust["runs"], 6)
        self.assertEqual(rust["completed"], 5)
        self.assertEqual(rust["in_progress"], 1)
        self.assertEqual(rust["success"], 1)
        self.assertEqual(rust["failure"], 2)
        self.assertEqual(rust["cancelled"], 1)
        self.assertEqual(rust["skipped"], 1)
        self.assertAlmostEqual(rust["success_rate"], 1 / 5)
        self.assertAlmostEqual(rust["cancel_rate"], 1 / 5)
        self.assertAlmostEqual(rust["total_minutes"], 22.0)
        self.assertAlmostEqual(rust["avg_minutes"], 22.0 / 5)
        self.assertEqual(rust["bot_runs"], 0)
        self.assertEqual(rust["pr_runs"], 0)

        script = rows["Script test suites"]
        self.assertEqual(script["bot_runs"], 1)
        self.assertAlmostEqual(script["bot_share"], 1.0)
        self.assertEqual(script["pr_runs"], 1)

    def test_rows_sorted_by_total_minutes(self):
        runs = [
            run(workflow="Small", start=0, minutes=1),
            run(workflow="Big", start=0, minutes=30),
        ]
        self.assertEqual([row["workflow"] for row in metrics.workflow_summary(runs)], ["Big", "Small"])


class CriticalPathTests(unittest.TestCase):
    def test_final_head_span_and_incomplete_groups(self):
        runs = [
            # PR 10: earlier head is ignored in favour of the latest head.
            run(start=0, minutes=5, sha="1" * 40, prs=(10,), run_id=1),
            run(start=30, minutes=10, sha="2" * 40, prs=(10,), run_id=2),
            run(
                workflow="Script test suites",
                path=".github/workflows/script-tests.yml",
                start=34,
                minutes=12,
                sha="2" * 40,
                prs=(10,),
                run_id=3,
                triggering_actor="github-actions[bot]",
            ),
            # PR 20: still running, excluded from the completed aggregates.
            run(start=0, minutes=1, sha="3" * 40, prs=(20,), conclusion="", run_id=4),
        ]
        path = metrics.pr_critical_path(runs)
        self.assertEqual(path["prs"], 2)
        self.assertEqual(path["complete_prs"], 1)
        self.assertEqual(path["incomplete_prs"], 1)
        self.assertAlmostEqual(path["median_minutes"], 16.0)
        self.assertAlmostEqual(path["max_minutes"], 16.0)
        slowest = path["slowest"][0]
        self.assertEqual(slowest["pr"], 10)
        self.assertEqual(slowest["head_sha"], "2" * 40)
        self.assertEqual(slowest["run_count"], 2)
        self.assertEqual(slowest["bot_runs"], 1)
        self.assertTrue(slowest["ci_included"])


    def test_skipped_runs_are_excluded_from_critical_path(self):
        runs = [
            run(start=0, minutes=5, sha="a" * 40, prs=(1,), run_id=1),
            run(
                conclusion="skipped",
                start=130,
                minutes=0,
                sha="a" * 40,
                prs=(1,),
                run_id=2,
            ),
        ]
        excluded = metrics.pr_critical_path(runs)
        self.assertFalse(excluded["includes_skipped"])
        self.assertEqual(excluded["complete_prs"], 1)
        self.assertEqual(excluded["slowest"][0]["run_count"], 1)
        self.assertAlmostEqual(excluded["slowest"][0]["minutes"], 5.0)
        included = metrics.pr_critical_path(runs, include_skipped=True)
        self.assertTrue(included["includes_skipped"])
        self.assertEqual(included["slowest"][0]["run_count"], 2)
        self.assertAlmostEqual(included["slowest"][0]["minutes"], 130.0)

    def test_head_with_only_skipped_runs_is_omitted_unless_requested(self):
        runs = [
            run(conclusion="skipped", start=0, minutes=0, sha="d" * 40, prs=(3,), run_id=1)
        ]
        excluded = metrics.pr_critical_path(runs)
        self.assertEqual(excluded["prs"], 0)
        included = metrics.pr_critical_path(runs, include_skipped=True)
        self.assertEqual(included["prs"], 1)
        self.assertEqual(included["complete_prs"], 1)

    def test_nearest_rank_percentile(self):
        self.assertIsNone(metrics.percentile([], 0.5))
        self.assertEqual(metrics.percentile([5, 1, 3, 2, 4], 0.5), 3)
        self.assertEqual(metrics.percentile([5, 1, 3, 2, 4], 0.9), 5)

    def test_head_with_latest_first_run_wins_and_failure_still_completes(self):
        runs = [
            # Head A is first observed at 0 and has a later run at 30.
            run(start=0, minutes=5, sha="a" * 40, prs=(1,), run_id=1),
            run(start=30, minutes=5, sha="a" * 40, prs=(1,), run_id=2),
            # Head B is first observed at 10 and fails; no ci.yml run exists.
            run(
                workflow="Pipeline Gates",
                path=".github/workflows/pipeline-gates.yml",
                conclusion="failure",
                start=10,
                minutes=5,
                sha="b" * 40,
                prs=(1,),
                run_id=3,
            ),
        ]
        path = metrics.pr_critical_path(runs)
        head = path["slowest"][0]
        self.assertEqual(head["head_sha"], "b" * 40)
        self.assertEqual(head["run_count"], 1)
        self.assertFalse(head["ci_included"])
        self.assertTrue(head["complete"])
        self.assertAlmostEqual(path["median_minutes"], 5.0)

    def test_cancelled_only_head_is_still_complete(self):
        runs = [run(conclusion="cancelled", start=0, minutes=3, sha="c" * 40, prs=(2,), run_id=1)]
        path = metrics.pr_critical_path(runs)
        self.assertEqual(path["complete_prs"], 1)
        self.assertEqual(path["slowest"][0]["minutes"], 3.0)


class SummaryAndRenderTests(unittest.TestCase):
    def test_totals_events_and_markdown(self):
        runs = [
            run(workflow="Rust CI", start=0, minutes=10, prs=(1,)),
            run(
                workflow="Rust CI",
                start=20,
                minutes=5,
                conclusion="failure",
                triggering_actor="github-actions[bot]",
                event="workflow_run",
            ),
            run(
                workflow="Rust CI",
                start=40,
                minutes=2,
                conclusion="cancelled",
                event="push",
                actor="cueikusuta",
            ),
        ]
        report = metrics.summarize_runs(runs, BASE, BASE + timedelta(hours=2))
        self.assertEqual(report["totals"]["runs"], 3)
        self.assertEqual(report["totals"]["bot_runs"], 1)
        self.assertEqual(report["totals"]["pr_runs"], 1)
        self.assertAlmostEqual(report["totals"]["total_minutes"], 17.0)
        self.assertEqual(report["events"][0]["event"], "pull_request")
        self.assertEqual(report["bots"][0]["actor"], "github-actions[bot]")
        report["collected_at"] = stamp(0)
        markdown = metrics.render_markdown(report)
        self.assertIn("# CI メトリクス", markdown)
        self.assertIn("| Rust CI | 3 | 3 |", markdown)
        self.assertIn("#1", markdown)
        self.assertIn("github-actions[bot]", markdown)

    def test_filter_window_applies_created_at_bounds(self):
        runs = [run(start=0), run(start=60)]
        kept = metrics.filter_window(runs, BASE + timedelta(minutes=30), BASE + timedelta(minutes=90))
        self.assertEqual([row["created_at"] for row in kept], [stamp(60)])

    def test_offline_snapshot_round_trip(self):
        runs = [run(start=0, minutes=4, prs=(7,))]
        with tempfile.TemporaryDirectory() as tmp:
            snapshot = Path(tmp) / "runs.json"
            snapshot.write_text(
                json.dumps(
                    {
                        "schema_version": 1,
                        "collected_at": stamp(0),
                        "window": {"since": stamp(0), "until": stamp(120)},
                        "runs": runs,
                    }
                ),
                encoding="utf-8",
            )
            buffer = io.StringIO()
            with redirect_stdout(buffer):
                code = metrics.main(["--input", str(snapshot), "--json"])
        self.assertEqual(code, 0)
        report = json.loads(buffer.getvalue())
        self.assertEqual(report["totals"]["runs"], 1)
        self.assertEqual(report["workflows"][0]["workflow"], "Rust CI")


class FetchTests(unittest.TestCase):
    def test_fetch_runs_chunks_the_window(self):
        calls = []

        def fake_query(*args):
            query = args[-1]
            created = query.split("created=")[1].split("&")[0]
            start, end = created.split("..")
            calls.append((start, end))
            return [{"workflow_runs": [{"id": int(start[11:13]), "name": "w", "created_at": start}]}]

        with patch.object(metrics, "gh_json", side_effect=fake_query):
            runs = metrics.fetch_runs(BASE, BASE + timedelta(hours=12), chunk_hours=6.0)
        self.assertEqual(len(calls), 2)
        self.assertEqual(len(runs), 2)
        self.assertEqual(calls[0][0], "2026-12-27T00:00:00Z")
        self.assertEqual(calls[1][1], "2026-12-27T12:00:00Z")

    def test_window_hitting_the_cap_splits_in_half(self):
        calls = []

        def fake_chunk(start, end):
            calls.append((start, end))
            if (end - start) > timedelta(hours=3):
                return [{"id": index} for index in range(metrics.RESULT_CAP)]
            return [{"id": 1}, {"id": 2}]

        with patch.object(metrics, "_fetch_chunk", side_effect=fake_chunk):
            items = metrics._fetch_window(BASE, BASE + timedelta(hours=6))
        self.assertEqual(len(calls), 3)
        self.assertEqual(len({item["id"] for item in items}), 2)
        self.assertEqual(calls[0], (BASE, BASE + timedelta(hours=6)))

    def test_depth_cap_fails_closed_instead_of_truncating(self):
        def always_capped(start, end):
            return [{"id": index} for index in range(metrics.RESULT_CAP)]

        with patch.object(metrics, "_fetch_chunk", side_effect=always_capped):
            with self.assertRaises(RuntimeError):
                metrics._fetch_window(BASE, BASE + timedelta(hours=6))


if __name__ == "__main__":
    unittest.main()
