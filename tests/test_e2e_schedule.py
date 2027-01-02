"""Contract tests for duration-aware E2E scheduling (scripts/e2e-schedule.cjs)."""
import json
import subprocess
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEDULE = ROOT / "scripts" / "e2e-schedule.cjs"
REPORTER = ROOT / "scripts" / "e2e-duration-reporter.cjs"
UPDATE = ROOT / "scripts" / "update-e2e-durations.cjs"


def run_node(script, args, cwd=ROOT, env=None):
    result = subprocess.run(
        ["node", str(script), *args],
        cwd=cwd,
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        encoding="utf-8",
        errors="replace",
        check=True,
    )
    return result.stdout


class E2eScheduleTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name)

    def tearDown(self):
        self.tmp.cleanup()

    def write_durations(self, mapping):
        path = self.dir / "durations.json"
        path.write_text(json.dumps({"files": mapping}), encoding="utf-8")
        return path

    def write_files(self, files):
        path = self.dir / "files.txt"
        path.write_text("\n".join(files) + "\n", encoding="utf-8")
        return path

    def plan(self, files, durations, shards, workers, full_game_shard=0):
        stdout = run_node(SCHEDULE, [
            "--files-file", str(self.write_files(files)),
            "--durations", str(self.write_durations(durations)),
            "--shards", str(shards),
            "--workers", str(workers),
            "--full-game-shard", str(full_game_shard),
        ])
        return json.loads(stdout)

    def test_every_file_is_assigned_once(self):
        files = [f"tests/e2e/t{i}.test.cjs" for i in range(11)]
        durations = {file: 100 * (i + 1) for i, file in enumerate(files)}
        plan = self.plan(files, durations, shards=4, workers=3)
        seen = []
        for shard in plan["shards"]:
            for worker in shard["workers"]:
                seen.extend(worker["files"])
        self.assertEqual(sorted(seen), sorted(files))

    def test_heavy_files_are_spread_across_shards(self):
        files = [f"tests/e2e/t{i}.test.cjs" for i in range(8)]
        durations = {files[0]: 40000, files[1]: 30000}
        for file in files[2:]:
            durations[file] = 1000
        plan = self.plan(files, durations, shards=4, workers=2)
        shard_of = {file: shard["shard"] for shard in plan["shards"] for file in shard["files"]}
        self.assertNotEqual(shard_of[files[0]], shard_of[files[1]])
        heavy_shards = [shard["shard"] for shard in plan["shards"] if len(shard["files"]) == 1]
        self.assertEqual(len(heavy_shards), 2)

    def test_without_durations_matches_round_robin(self):
        files = [f"tests/e2e/t{i:02d}.test.cjs" for i in range(10)]
        plan = self.plan(files, {}, shards=4, workers=1)
        for index in range(4):
            expected = [file for i, file in enumerate(files) if i % 4 == index]
            self.assertEqual(plan["shards"][index]["files"], expected)

    def test_workers_balance_within_shard(self):
        files = [f"tests/e2e/t{i}.test.cjs" for i in range(6)]
        durations = {files[0]: 8000, files[1]: 7000, files[2]: 6000, files[3]: 2000, files[4]: 1000, files[5]: 1000}
        plan = self.plan(files, durations, shards=1, workers=2)
        loads = [worker["loadMs"] for worker in plan["shards"][0]["workers"]]
        self.assertEqual(loads, [12000, 13000])

    def test_worker_buckets_run_in_path_order(self):
        files = ["tests/e2e/c.test.cjs", "tests/e2e/a.test.cjs", "tests/e2e/b.test.cjs"]
        durations = {files[0]: 3000, files[1]: 1000, files[2]: 2000}
        plan = self.plan(files, durations, shards=1, workers=2)
        for worker in plan["shards"][0]["workers"]:
            self.assertEqual(worker["files"], sorted(worker["files"]))

    def test_full_game_shard_gets_less_test_work(self):
        files = [f"tests/e2e/t{i:02d}.test.cjs" for i in range(16)]
        durations = {file: 5000 for file in files}
        without = self.plan(files, durations, shards=4, workers=1)
        with_game = self.plan(files, durations, shards=4, workers=1, full_game_shard=4)
        self.assertEqual(min(s["testMs"] for s in without["shards"]),
                         max(s["testMs"] for s in without["shards"]))
        self.assertEqual(with_game["shards"][3]["fullGameMs"], 20000)
        self.assertLess(with_game["shards"][3]["testMs"], with_game["shards"][0]["testMs"])

    def test_full_game_weight_scales_with_workers(self):
        files = [f"tests/e2e/t{i:02d}.test.cjs" for i in range(64)]
        durations = {file: 10000 for file in files}
        one_worker = self.plan(files, durations, shards=4, workers=1, full_game_shard=4)
        four_workers = self.plan(files, durations, shards=4, workers=4, full_game_shard=4)
        self.assertLess(four_workers["shards"][3]["testMs"], one_worker["shards"][3]["testMs"])
        walls = [shard["workerMaxMs"] for shard in four_workers["shards"]]
        self.assertLessEqual(max(walls) - min(walls), 20000)

    def test_unknown_file_uses_measured_median(self):
        files = ["tests/e2e/known.test.cjs", "tests/e2e/new.test.cjs"]
        plan = self.plan(files, {"tests/e2e/known.test.cjs": 3000}, shards=1, workers=1)
        self.assertEqual(plan["defaultMs"], 3000)

    def test_reporter_emits_per_file_durations(self):
        one = (self.dir / "tests" / "e2e" / "one.test.cjs").as_posix()
        two = (self.dir / "tests" / "e2e" / "two.test.cjs").as_posix()
        script = (
            "const reporter = require(process.argv[1]);"
            "const stream = reporter();"
            "stream.on('data', chunk => process.stdout.write(String(chunk)));"
            "const one = process.argv[2];"
            "const two = process.argv[3];"
            "stream.write({type: 'test:pass', data: {name: 'a', file: one, nesting: 0, details: {duration_ms: 12.5}}});"
            "stream.write({type: 'test:pass', data: {name: 'b', file: one, nesting: 0, details: {duration_ms: 7.5}}});"
            "stream.write({type: 'test:pass', data: {name: 'c', file: two, nesting: 1, details: {duration_ms: 99}}});"
            "stream.write({type: 'test:pass', data: {name: 'd', file: two, nesting: 0, details: {duration_ms: 30}}});"
            "stream.end();"
        )
        result = subprocess.run(
            ["node", "-e", script, str(REPORTER), one, two],
            cwd=self.dir,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            encoding="utf-8",
            errors="replace",
            check=True,
        )
        line = next(l for l in result.stdout.splitlines() if "# e2e-file-durations " in l)
        measured = json.loads(line.split("# e2e-file-durations ", 1)[1])
        self.assertEqual(measured, {
            "tests/e2e/one.test.cjs": 20,
            "tests/e2e/two.test.cjs": 30,
        })

    def test_update_script_parses_worker_lines(self):
        log = (
            "[w1] # e2e-file-durations {\"tests/e2e/a.test.cjs\": 100, \"tests/e2e/b.test.cjs\": 300}\n"
            "[w2] # e2e-file-durations {\"tests/e2e/a.test.cjs\": 120}\n"
            "noise\n"
        )
        (self.dir / "log.txt").write_text(log, encoding="utf-8")
        result = subprocess.run(
            ["node", "-e", (
                "const m = require(process.argv[1]);"
                "const fs = require('node:fs');"
                "const samples = m.parseDurationSamples(fs.readFileSync(process.argv[2], 'utf8'));"
                "process.stdout.write(JSON.stringify(m.buildTable(samples)));"
            ), str(UPDATE), str(self.dir / "log.txt")],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            encoding="utf-8",
            errors="replace",
            check=True,
        )
        table = json.loads(result.stdout)
        self.assertEqual(table, {"tests/e2e/a.test.cjs": 110, "tests/e2e/b.test.cjs": 300})

    def test_fill_missing_uses_the_table_median(self):
        result = subprocess.run(
            ["node", "-e", (
                "const m = require(process.argv[1]);"
                "process.stdout.write(JSON.stringify(m.fillMissing({"
                "'tests/e2e/a.test.cjs': 100, 'tests/e2e/b.test.cjs': 300, 'tests/e2e/z.test.cjs': 0},"
                "['tests/e2e/a.test.cjs', 'tests/e2e/c.test.cjs', 'tests/e2e/z.test.cjs'])))"
            ), str(UPDATE)],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            encoding="utf-8",
            errors="replace",
            check=True,
        )
        filled = json.loads(result.stdout)
        self.assertEqual(filled["files"], {
            "tests/e2e/a.test.cjs": 100,
            "tests/e2e/b.test.cjs": 300,
            "tests/e2e/c.test.cjs": 200,
            "tests/e2e/z.test.cjs": 200,
        })
        self.assertEqual(filled["added"], ["tests/e2e/c.test.cjs", "tests/e2e/z.test.cjs"])

    def test_fill_missing_cli_leaves_a_complete_table_unchanged(self):
        table = self.dir / "durations.json"
        table.write_text(json.dumps({
            "source_runs": ["1"],
            "files": {"tests/e2e/a.test.cjs": 100},
        }), encoding="utf-8")
        output = run_node(UPDATE, ["--fill-missing", "--out", str(table)])
        self.assertIn("filled", output)
        written = json.loads(table.read_text(encoding="utf-8"))
        repo_tests = sorted(f"tests/e2e/{p.name}" for p in (ROOT / "tests" / "e2e").glob("*.test.cjs"))
        self.assertTrue(set(repo_tests) <= set(written["files"]))
        self.assertEqual(written["files"]["tests/e2e/a.test.cjs"], 100)
        self.assertEqual(written["files"][repo_tests[0]], 100)
        self.assertEqual(written["source_runs"], ["1"])
        again = run_node(UPDATE, ["--fill-missing", "--out", str(table)])
        self.assertNotIn("filled", again)


if __name__ == "__main__":
    unittest.main()
