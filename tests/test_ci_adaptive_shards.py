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

    def test_job_page_must_match_reported_total(self):
        jobs = [{"status": "completed"}] * 49 + [{"status": "queued"}]
        for total in (49, 50, 51):
            responses = [
                {"workflow_runs": [{"id": 101}]},
                {"workflow_runs": []},
                {"total_count": total, "jobs": jobs},
            ]
            with self.subTest(total=total), mock.patch.object(
                mod, "_github_get_json", side_effect=responses
            ) as request:
                if total == 50:
                    self.assertEqual(mod.query_live_job_counts("o/r", "tok"), (0, 1))
                else:
                    with self.assertRaisesRegex(ValueError, f"run 101: received 50 of {total}"):
                        mod.query_live_job_counts("o/r", "tok")
                self.assertEqual(request.call_count, 3)

    def test_invalid_run_lists_raise_before_job_queries(self):
        empty = {"workflow_runs": []}
        malformed = [None, {}, {"workflow_runs": None}, {"workflow_runs": {}}]
        for run in (None, {}, {"id": True}, {"id": 0}, {"id": "123"}, {"id": 1.5}):
            malformed.append({"workflow_runs": [run]})
        for bad in malformed:
            for pages in ([bad, empty], [empty, bad]):
                with self.subTest(pages=pages), mock.patch.object(
                    mod, "_github_get_json", side_effect=pages
                ), self.assertRaises(ValueError):
                    mod.query_live_job_counts("o/r", "tok", api_base="https://api.example")

    def test_empty_run_lists_are_idle(self):
        with mock.patch.object(mod, "_github_get_json", return_value={"workflow_runs": []}) as get:
            result = mod.query_live_job_counts("o/r", "tok", api_base="https://api.example")
        self.assertEqual(result, (0, 0))
        self.assertEqual(get.call_count, 2)

    def test_run_seen_in_both_states_is_counted_once(self):
        page = {"workflow_runs": [{"id": 101}]}
        jobs = {"total_count": 1, "jobs": [{"status": "queued"}]}
        with mock.patch.object(mod, "_github_get_json", side_effect=[page, page, jobs]) as get:
            result = mod.query_live_job_counts("o/r", "tok", api_base="https://api.example")
        self.assertEqual(result, (0, 1))
        self.assertEqual(get.call_count, 3)

    def test_query_live_job_counts_ignores_zero_job_queued_runs(self):
        responses = {
            "https://api.example/repos/o/r/actions/runs?status=in_progress&per_page=50": {
                "workflow_runs": [{"id": 101}]
            },
            "https://api.example/repos/o/r/actions/runs?status=queued&per_page=50": {
                "workflow_runs": [{"id": 202}]
            },
            "https://api.example/repos/o/r/actions/runs/101/jobs?per_page=50": {
                "total_count": 3,
                "jobs": [
                    {"status": "in_progress"},
                    {"status": "in_progress"},
                    {"status": "completed"},
                ]
            },
            "https://api.example/repos/o/r/actions/runs/202/jobs?per_page=50": {
                "total_count": 0,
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




class ChooseBuildModeTests(unittest.TestCase):
    def test_keeps_split_when_queued_but_free_slots_exist(self) -> None:
        # A queued backlog alone no longer forces single.
        mode, reason = mod.choose_build_mode(active_in_progress=2, queued=1, max_concurrent=20)
        self.assertEqual(mode, "split")
        self.assertIn("queued=1 free=19/20 -> split", reason)

    def test_queued_backlog_blocks_split3_but_allows_split(self) -> None:
        # Measured run 51855809491: active=11 queued=5 -> free=10.
        mode, reason = mod.choose_build_mode(active_in_progress=11, queued=5, max_concurrent=20)
        self.assertEqual(mode, "split")
        self.assertIn("free=10/20 -> split", reason)

    def test_congested_runners_still_split(self) -> None:
        # Measured single-fallback runs 51856234476 (active=17 queued=3) and
        # 51856047014 (active=18 queued=12): single took 432-508s vs split ~240s.
        for active, queued in ((17, 3), (18, 12), (19, 0)):
            mode, _ = mod.choose_build_mode(active_in_progress=active, queued=queued, max_concurrent=20)
            self.assertEqual(mode, "split", f"active={active} queued={queued}")

    def test_never_degrades_to_single_when_no_free_slots(self) -> None:
        # active=20 -> other=19 -> free=1: still split. 2026-12-31 runs chose
        # single here and took 477-658s vs 226-348s for split.
        for queued in (0, 3):
            mode, reason = mod.choose_build_mode(
                active_in_progress=20, queued=queued, max_concurrent=20
            )
            self.assertEqual(mode, "split", f"queued={queued}")
            self.assertIn("free=1/20 -> split", reason)

    def test_selects_split_when_free_slots_between_five_and_eleven(self) -> None:
        # active=16 -> other=15 -> free=5; active=13 -> free=8; active=10 -> free=11
        for active, free in ((16, 5), (13, 8), (10, 11)):
            mode, reason = mod.choose_build_mode(active_in_progress=active, queued=0, max_concurrent=20)
            self.assertEqual(mode, "split", f"active={active}")
            self.assertIn(f"free={free}/20 -> split", reason)

    def test_selects_split3_when_free_slots_at_least_twelve(self) -> None:
        # active=9 -> other=8 -> free=12 >= 12 -> split3
        mode, reason = mod.choose_build_mode(active_in_progress=9, queued=0, max_concurrent=20)
        self.assertEqual(mode, "split3")
        self.assertIn("free=12/20 -> split3", reason)

    def test_respects_allow_split3_false(self) -> None:
        mode, _ = mod.choose_build_mode(active_in_progress=1, queued=0, max_concurrent=20, allow_split3=False)
        self.assertEqual(mode, "split")

    def test_respects_allow_split_false(self) -> None:
        mode, _ = mod.choose_build_mode(active_in_progress=1, queued=0, max_concurrent=20, allow_split=False)
        self.assertEqual(mode, "single")

    def test_plan_limits_with_idle_runners(self) -> None:
        for jobs, cap, build, shards in [
            ("", "  ", "split3", "4"),
            ("20", "2", "split3", "2"),
            ("bad", "4", "split", "1"),
            ("0", "4", "split", "1"),
            ("20", "bad", "split3", "1"),
            ("20", "-1", "split3", "1"),
        ]:
            env = {
                "GITHUB_REPOSITORY": "owner/repo",
                "GITHUB_TOKEN": "dummy",
                "CI_MAX_CONCURRENT_JOBS": jobs,
                "CI_MAX_SHARDS": cap,
            }
            with self.subTest(jobs=jobs, cap=cap), mock.patch.dict(
                os.environ, env, clear=True
            ), mock.patch.object(mod, "query_live_job_counts", return_value=(2, 0)), mock.patch.object(
                mod, "_write_github_outputs"
            ) as output:
                self.assertEqual(mod.cmd_plan_build(), 0)
                self.assertEqual(output.call_args.args[0]["build_mode"], build)
                self.assertEqual(mod.cmd_plan(), 0)
                self.assertEqual(output.call_args.args[0]["shards"], shards)

    def test_cmd_plan_build_falls_back_to_split_on_api_error(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out_file = Path(tmp) / "gh_out.txt"
            env = {
                "GITHUB_OUTPUT": str(out_file),
                "GITHUB_REPOSITORY": "cueikusuta/agricola-re-ai",
                "GITHUB_TOKEN": "dummy",
                "CI_MAX_CONCURRENT_JOBS": "20",
            }
            with mock.patch.dict(os.environ, env, clear=False), mock.patch.object(
                mod, "query_live_job_counts", side_effect=OSError("network down")
            ):
                rc = mod.cmd_plan_build()
            self.assertEqual(rc, 0)
            text = out_file.read_text(encoding="utf-8")
            self.assertIn("build_mode=split\n", text)
            self.assertIn("integration_shards=[1]\n", text)
            self.assertIn("integration_shard_total=1\n", text)
            self.assertIn("unit_shards=[1]\n", text)
            self.assertIn("unit_shard_total=1\n", text)
            self.assertIn("api_error", text)

    def test_cmd_plan_build_emits_split3_shard_matrix_when_idle(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out_file = Path(tmp) / "gh_out.txt"
            env = {
                "GITHUB_OUTPUT": str(out_file),
                "GITHUB_REPOSITORY": "cueikusuta/agricola-re-ai",
                "GITHUB_TOKEN": "dummy",
                "CI_MAX_CONCURRENT_JOBS": "20",
            }
            with mock.patch.dict(os.environ, env, clear=False), mock.patch.object(
                mod, "query_live_job_counts", return_value=(2, 0)
            ):
                rc = mod.cmd_plan_build()
            self.assertEqual(rc, 0)
            text = out_file.read_text(encoding="utf-8")
            self.assertIn("build_mode=split3\n", text)
            self.assertIn("integration_shards=[1, 2]\n", text)
            self.assertIn("integration_shard_total=2\n", text)
            self.assertIn("unit_shards=[1, 2]\n", text)
            self.assertIn("unit_shard_total=2\n", text)
            matrix_line = next(line for line in text.splitlines() if line.startswith("suite_matrix="))
            self.assertEqual(
                json.loads(matrix_line.split("=", 1)[1]),
                [
                    {"suite": "unit", "shard": 1, "total": 2},
                    {"suite": "unit", "shard": 2, "total": 2},
                    {"suite": "integration", "shard": 1, "total": 2},
                    {"suite": "integration", "shard": 2, "total": 2},
                ],
            )

    def test_cmd_plan_build_keeps_split_when_congested_with_queued_jobs(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            out_file = Path(tmp) / "gh_out.txt"
            env = {
                "GITHUB_OUTPUT": str(out_file),
                "GITHUB_REPOSITORY": "cueikusuta/agricola-re-ai",
                "GITHUB_TOKEN": "dummy",
                "CI_MAX_CONCURRENT_JOBS": "20",
            }
            with mock.patch.dict(os.environ, env, clear=False), mock.patch.object(
                mod, "query_live_job_counts", return_value=(17, 3)
            ):
                rc = mod.cmd_plan_build()
            self.assertEqual(rc, 0)
            text = out_file.read_text(encoding="utf-8")
            self.assertIn("build_mode=split\n", text)
            self.assertIn("integration_shards=[1]\n", text)
            self.assertIn("integration_shard_total=1\n", text)
            self.assertIn("unit_shards=[1]\n", text)
            self.assertIn("unit_shard_total=1\n", text)
            self.assertIn("suite_matrix=[]\n", text)
            self.assertIn("queued=3 free=4/20 -> split", text)




class IntegrationTargetsTests(unittest.TestCase):
    def test_extracts_only_integration_test_targets_excluding_lib_and_bins(self) -> None:
        meta = {
            "packages": [
                {
                    "name": "agricola-re-ai",
                    "targets": [
                        {"name": "agricola-re-ai", "kind": ["lib"]},
                        {"name": "eval_harness", "kind": ["bin"]},
                        {"name": "tests_bundle_1", "kind": ["test"]},
                        {"name": "tests_bundle_0", "kind": ["test"]},
                        {"name": "card_scenarios", "kind": ["test"]},
                    ],
                },
                {
                    "name": "other-crate",
                    "targets": [{"name": "ignored", "kind": ["test"]}],
                },
            ]
        }
        self.assertEqual(
            mod.integration_test_flags_from_metadata(meta),
            ["--test", "card_scenarios", "--test", "tests_bundle_0", "--test", "tests_bundle_1"],
        )

    def test_two_shards_form_disjoint_complete_partition_with_tested_bins(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            tested_bin = Path(tmp) / "eval_harness.rs"
            tested_bin.write_text("#[cfg(test)]\nmod tests { #[test] fn ok() {} }\n", encoding="utf-8")
            tested_bin2 = Path(tmp) / "paired_eval.rs"
            tested_bin2.write_text("#[test] fn ok2() {}\n", encoding="utf-8")
            plain_bin = Path(tmp) / "main.rs"
            plain_bin.write_text("fn main() {}\n", encoding="utf-8")
            meta = {
                "packages": [
                    {
                        "name": "agricola-re-ai",
                        "targets": [
                            {"name": "agricola-re-ai", "kind": ["lib"]},
                            {"name": "eval_harness", "kind": ["bin"], "src_path": str(tested_bin)},
                            {"name": "paired_eval", "kind": ["bin"], "src_path": str(tested_bin2)},
                            {"name": "agricola-re-ai", "kind": ["bin"], "src_path": str(plain_bin)},
                            {"name": "tests_bundle_0", "kind": ["test"]},
                            {"name": "tests_bundle_1", "kind": ["test"]},
                            {"name": "tests_bundle_2", "kind": ["test"]},
                            {"name": "tests_bundle_3", "kind": ["test"]},
                            {"name": "eval_harness_smoke", "kind": ["test"]},
                            {"name": "m1_final_acceptance", "kind": ["test"]},
                            {"name": "card_scenarios", "kind": ["test"]},
                            {"name": "integration_acceptance", "kind": ["test"]},
                            {"name": "a006_storage_barn", "kind": ["test"]},
                            {"name": "rule_regressions", "kind": ["test"]},
                        ],
                    }
                ]
            }
            full = mod.integration_test_flags_from_metadata(meta, include_tested_bins=True)
            s1 = mod.integration_test_flags_from_metadata(meta, shard_index=1, shard_total=2, include_tested_bins=True)
            s2 = mod.integration_test_flags_from_metadata(meta, shard_index=2, shard_total=2, include_tested_bins=True)
            def pairs(flags):
                return set(zip(flags[0::2], flags[1::2]))
            p_full, p1, p2 = pairs(full), pairs(s1), pairs(s2)
            self.assertEqual(p1 & p2, set())
            self.assertEqual(p1 | p2, p_full)
            self.assertNotIn(("--bin", "agricola-re-ai"), p_full)
            self.assertIn(("--bin", "eval_harness"), p_full)
            self.assertIn(("--bin", "paired_eval"), p_full)
            self.assertIn(("--test", "m1_final_acceptance"), p1)
            self.assertIn(("--test", "eval_harness_smoke"), p2)
            # Rebalanced bundle pairing (2026-12-26): shard 1 takes bundle 0+3,
            # shard 2 takes bundle 1+2 so test CPU and compile time match.
            self.assertIn(("--test", "tests_bundle_0"), p1)
            self.assertIn(("--test", "tests_bundle_3"), p1)
            self.assertIn(("--test", "tests_bundle_1"), p2)
            self.assertIn(("--test", "tests_bundle_2"), p2)


if __name__ == "__main__":
    unittest.main()
