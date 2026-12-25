import copy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

from scripts import perf_merge


def reports():
    scenario = dict(name="early", players=2, round=1, phase="early",
                    additional_action_space_enabled=False, uses_cards=False,
                    card_definitions=0, position_identity={"state_hash": "abc"},
                    clone={"median_us": 100})
    timing = dict(harness_version=2, engine_version="v1", rules_version="test",
                  log_version=5, seed=42, quick_mode=True, alloc_only=False,
                  alloc_instrumented=False, environment={"cpu": "plain"},
                  scenarios=[scenario, dict(scenario, name="late")])
    alloc = copy.deepcopy(timing)
    alloc.update(alloc_only=True, alloc_instrumented=True, environment={"cpu": "counted"})
    alloc["scenarios"].reverse()
    for i, row in enumerate(alloc["scenarios"]):
        row.pop("clone")
        for field in perf_merge.ALLOC_FIELDS:
            row[field] = i
    return timing, alloc


class MergeTests(unittest.TestCase):
    def test_cli_preserves_timing_order_and_rejects_bad_input_before_write(self):
        timing, alloc = reports()
        with tempfile.TemporaryDirectory() as folder:
            a, b, out = [Path(folder) / f for f in ("time", "alloc", "merged")]
            cmd = [sys.executable, perf_merge.__file__, a, b, out]
            a.write_text(json.dumps(timing))
            b.write_text(json.dumps(alloc))
            subprocess.run(cmd, check=True)
            original = out.read_bytes()
            report = json.loads(original)
            self.assertEqual(report["alloc_report_environment"], alloc["environment"])
            self.assertEqual(report["environment"], timing["environment"])
            first, second = report["scenarios"]
            self.assertEqual(first["clone"]["median_us"], 100)
            for op in (
                "clone",
                "observation",
                "sample_game",
                "sample_game_with_template",
                "indexed_card_set_build",
            ):
                for metric in ("allocations", "allocated_bytes"):
                    self.assertEqual([row[f"{op}_{metric}"] for row in (first, second)], [1, 0])
            del alloc["scenarios"][0]["clone_allocations"]
            b.write_text(json.dumps(alloc))
            result = subprocess.run(cmd, capture_output=True)
            self.assertEqual(result.returncode, 1)
            self.assertIn(b"clone_allocations", result.stderr)
            self.assertEqual(out.read_bytes(), original)

    def test_identity_mismatch_and_both_missing(self):
        groups = [
            (lambda r: r, "harness_version engine_version rules_version log_version seed quick_mode"),
            (lambda r: r["scenarios"][0],
             "players round phase additional_action_space_enabled uses_cards card_definitions"),
            (lambda r: r["scenarios"][0]["position_identity"], "state_hash"),
        ]
        for select, keys in groups:
            for key in keys.split():
                with self.subTest(key=key):
                    a, b = reports()
                    b["scenarios"].reverse()
                    select(a)[key] = "changed"
                    with self.assertRaisesRegex(ValueError, key):
                        perf_merge.merge_reports(a, b)
                    del select(a)[key], select(b)[key]
                    with self.assertRaisesRegex(ValueError, key):
                        perf_merge.merge_reports(a, b)

    def test_flags_and_scenario_sets(self):
        for side in (0, 1):
            for flag in ("alloc_only", "alloc_instrumented"):
                pair = reports()
                pair[side][flag] = not pair[side][flag]
                with self.assertRaisesRegex(ValueError, flag):
                    perf_merge.merge_reports(*pair)
                del pair[side][flag]
                with self.assertRaisesRegex(ValueError, flag):
                    perf_merge.merge_reports(*pair)
            pair = reports()
            rows = pair[side]["scenarios"]
            rows.pop()
            with self.assertRaisesRegex(ValueError, "set mismatch"):
                perf_merge.merge_reports(*pair)
            rows.append(rows[0])
            with self.assertRaisesRegex(ValueError, "duplicate"):
                perf_merge.merge_reports(*pair)

    def test_matching_invalid_hashes(self):
        for value in ("  ", 123):
            a, b = reports()
            for report in (a, b):
                for row in report["scenarios"]:
                    row["position_identity"]["state_hash"] = value
            with self.assertRaisesRegex(ValueError, "state_hash"):
                perf_merge.merge_reports(a, b)

    def test_invalid_measurement(self):
        for value in (None, True, -1, float("inf"), float("nan")):
            a, b = reports()
            b["scenarios"][0]["clone_allocations"] = value
            with self.assertRaisesRegex(ValueError, "clone_allocations"):
                perf_merge.merge_reports(a, b)
