import copy
import hashlib
import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from eval_combine_shards import RunError, combine
from test_eval_report import make_run


class CombineShardsTest(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.base = Path(self.temp.name)
        self.manifest, self.rows = make_run(blocks=2)
        self.manifest["code_sha"] = "a" * 40
        self.manifest["condition_parts"] = {"ruleset": "test-rules"}
        self.manifest["comparison_design"] = {"comparison_kind": "game_policy", "changed_factors": ["game_policy"]}
        self.manifest["preregistration"].update(comparison_kind="game_policy", changed_factors=["game_policy"])

    def shard(self, name, first, count, *, manifest_change=None):
        root = self.base / name
        (root / "shard-0").mkdir(parents=True)
        manifest = copy.deepcopy(self.manifest)
        manifest["seeds"].update(first_block=first, blocks=count)
        if manifest_change:
            manifest_change(manifest)
        pre = {key: manifest[key] for key in ("arms", "compute_budget", "comparison_design", "preregistration", "code_sha", "condition_id", "condition_parts", "seeds", "players", "cards", "card_set_count", "card_set_hash", "draft")}
        pre_bytes = json.dumps(pre).encode()
        (root / "run-manifest.pre.json").write_bytes(pre_bytes)
        manifest["preregistration_sha256"] = hashlib.sha256(pre_bytes).hexdigest()
        (root / "run-manifest.json").write_text(json.dumps(manifest), encoding="utf-8")
        rows = [r for r in self.rows if first <= r["block_index"] < first + count]
        (root / "shard-0" / "matches.jsonl").write_text("".join(json.dumps(r) + "\n" for r in rows), encoding="utf-8")
        return root

    def test_complete_partition_matches_unsharded_report(self):
        a, b = self.shard("a", 0, 1), self.shard("b", 1, 1)
        result = combine([a, b], 0, 2)
        self.assertEqual(result["completeness"]["total_games"], 16)
        self.assertTrue(result["completeness"]["all_replay_verified"])
        self.assertEqual(len(result["source"]["shards"]), 2)

    def test_missing_or_duplicate_blocks_fail_closed(self):
        a = self.shard("a", 0, 1)
        with self.assertRaises(RunError):
            combine([a], 0, 2)
        with self.assertRaises(RunError):
            combine([a, a], 0, 1)

    def test_condition_mismatch_fails_closed(self):
        a = self.shard("a", 0, 1)
        b = self.shard("b", 1, 1, manifest_change=lambda m: m.update(code_sha="another"))
        with self.assertRaises(RunError):
            combine([a, b], 0, 2)

    def test_preregistration_seed_or_code_tampering_is_rejected(self):
        for key, value in (("code_sha", "f" * 40), ("seeds", {"seed_start": 99999999}),
                           ("condition_parts", {"ruleset": "other"})):
            with self.subTest(key=key):
                root = self.shard(key, 0, 1)
                pre_path = root / "run-manifest.pre.json"
                pre = json.loads(pre_path.read_text(encoding="utf-8"))
                pre[key] = value
                pre_bytes = json.dumps(pre).encode()
                pre_path.write_bytes(pre_bytes)
                manifest_path = root / "run-manifest.json"
                manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
                manifest["preregistration_sha256"] = hashlib.sha256(pre_bytes).hexdigest()
                manifest_path.write_text(json.dumps(manifest), encoding="utf-8")
                with self.assertRaises(RunError):
                    combine([root], 0, 1)


if __name__ == "__main__":
    unittest.main()
