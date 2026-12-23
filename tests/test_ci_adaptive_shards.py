import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from scripts import ci_adaptive_shards as mod


class AdaptiveShardsPlannerTests(unittest.TestCase):
    def test_queued_jobs_always_fall_back_to_inline(self):
        shards, reason = mod.choose_shard_count(active_in_progress=4, queued=1, max_concurrent=20)
        self.assertEqual(shards, 1)
        self.assertIn("queued=1>0", reason)

    def test_idle_load_scales_up_to_four_shards(self):
        for active in (1, 5, 10):
            shards, _ = mod.choose_shard_count(active_in_progress=active, queued=0, max_concurrent=20)
            self.assertEqual(shards, 4, f"active={active}")

    def test_median_load_uses_three_shards(self):
        for active in (11, 12, 13):
            shards, _ = mod.choose_shard_count(active_in_progress=active, queued=0, max_concurrent=20)
            self.assertEqual(shards, 3, f"active={active}")

    def test_busy_load_degrades_to_two_shards(self):
        for active in (14, 15):
            shards, _ = mod.choose_shard_count(active_in_progress=active, queued=0, max_concurrent=20)
            self.assertEqual(shards, 2, f"active={active}")

    def test_congested_load_degrades_to_inline_with_zero_overhead(self):
        for active in (16, 17, 20, 25):
            shards, _ = mod.choose_shard_count(active_in_progress=active, queued=0, max_concurrent=20)
            self.assertEqual(shards, 1, f"active={active}")

    def test_respects_max_shards_cap(self):
        shards, _ = mod.choose_shard_count(active_in_progress=1, queued=0, max_concurrent=20, max_shards=2)
        self.assertEqual(shards, 2)
        shards_one, _ = mod.choose_shard_count(active_in_progress=1, queued=0, max_concurrent=20, max_shards=1)
        self.assertEqual(shards_one, 1)

    def test_cmd_plan_writes_github_output_and_falls_back_on_api_error(self):
        with tempfile.TemporaryDirectory() as tmp:
            out_file = Path(tmp) / "github_output.txt"
            env = {
                "GITHUB_OUTPUT": str(out_file),
                "GITHUB_REPOSITORY": "cueikusuta/agricola-re-ai",
                "GITHUB_TOKEN": "dummy",
                "CI_FORCE_SHARDS": "",
            }
            with mock.patch.dict(os.environ, env, clear=False):
                with mock.patch.object(mod, "query_live_job_counts", side_effect=TimeoutError("boom")):
                    rc = mod.cmd_plan()
            self.assertEqual(rc, 0)
            lines = dict(line.split("=", 1) for line in out_file.read_text(encoding="utf-8").splitlines())
            self.assertEqual(lines["shards"], "1")
            self.assertEqual(lines["mode"], "inline")
            self.assertEqual(lines["matrix"], "[]")
            self.assertIn("api_error", lines["reason"])

    def test_cmd_plan_sharded_output_format(self):
        with tempfile.TemporaryDirectory() as tmp:
            out_file = Path(tmp) / "github_output.txt"
            env = {
                "GITHUB_OUTPUT": str(out_file),
                "GITHUB_REPOSITORY": "cueikusuta/agricola-re-ai",
                "GITHUB_TOKEN": "dummy",
                "CI_FORCE_SHARDS": "",
            }
            with mock.patch.dict(os.environ, env, clear=False):
                with mock.patch.object(mod, "query_live_job_counts", return_value=(6, 0)):
                    rc = mod.cmd_plan()
            self.assertEqual(rc, 0)
            lines = dict(line.split("=", 1) for line in out_file.read_text(encoding="utf-8").splitlines())
            self.assertEqual(lines["shards"], "4")
            self.assertEqual(lines["mode"], "sharded")
            self.assertEqual(json.loads(lines["matrix"]), [1, 2, 3, 4])

    def test_query_live_job_counts_ignores_zero_job_queued_runs(self):
        responses = {
            "https://api.example/repos/o/r/actions/runs?status=in_progress&per_page=50": {
                "workflow_runs": [{"id": 101}]
            },
            "https://api.example/repos/o/r/actions/runs?status=queued&per_page=50": {
                "workflow_runs": [{"id": 202}]
            },
            "https://api.example/repos/o/r/actions/runs/101/jobs?per_page=50": {
                "jobs": [
                    {"status": "in_progress"},
                    {"status": "in_progress"},
                    {"status": "completed"},
                ]
            },
            "https://api.example/repos/o/r/actions/runs/202/jobs?per_page=50": {
                "jobs": []
            },
        }
        with mock.patch.object(mod, "_github_get_json", side_effect=lambda url, _tok: responses[url]):
            active, queued = mod.query_live_job_counts("o/r", "tok", api_base="https://api.example")
        self.assertEqual((active, queued), (2, 0))


class CargoTimingsSummaryTests(unittest.TestCase):
    def test_parse_and_summarize_unit_data(self):
        sample_units = [
            {"name": "serde", "target": "", "mode": "todo", "start": 0.0, "duration": 5.0},
            {"name": "agricola-re-ai", "target": " lib", "mode": "todo", "start": 5.0, "duration": 110.0, "rmeta_time": 42.0},
            {"name": "agricola-re-ai", "target": " lib (test)", "mode": "test", "start": 47.0, "duration": 135.5},
            {"name": "agricola-re-ai", "target": " test \"tests_bundle_0\"", "mode": "test", "start": 115.0, "duration": 22.0},
        ]
        html = f"<html><script>const UNIT_DATA = {json.dumps(sample_units)};</script></html>"
        parsed = mod.parse_cargo_timings_html(html)
        self.assertEqual(len(parsed), 4)
        summary = mod.summarize_cargo_timings(parsed, top_n=5)
        self.assertIn("lib_unit_tests", summary)
        self.assertIn("tests_bundle", summary)
        self.assertIn("135.5s", summary)


if __name__ == "__main__":
    unittest.main()
