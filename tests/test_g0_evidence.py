"""Fail-closed tests for the G0 evidence generator (#167 C review P1)."""
import json
import tempfile
import unittest
from pathlib import Path

from scripts.g0_evidence import build, normalise_card_mode, sha256_hex


def rows_jsonl(blocks=2, players=2, first_seed=120, block_offset=0):
    lines = []
    for block in range(block_offset, block_offset + blocks):
        for arm in ("candidate", "baseline"):
            for seat in range(players):
                lines.append(json.dumps({
                    "block_index": block,
                    "seed": first_seed + block,
                    "arm_id": arm,
                    "candidate_seat": seat,
                }))
    return "\n".join(lines) + "\n"


class G0EvidenceTests(unittest.TestCase):
    def setUp(self):
        self.folder = tempfile.TemporaryDirectory()
        self.root = Path(self.folder.name)

    def tearDown(self):
        self.folder.cleanup()

    def write(self, name, text):
        path = self.root / name
        path.write_text(text, encoding="utf-8")
        return path

    def generate(self, matches, **overrides):
        arguments = {
            "mode": "cardless_2p",
            "players": 2,
            "card_mode": "none",
            "matches": matches if isinstance(matches, list) else [matches],
            "artifact_url": "https://example.invalid/run/1",
            "code_sha": "abc123",
            "checks": None,
        }
        arguments.update(overrides)
        return build(**arguments)

    def test_digest_is_computed_from_the_artifact(self):
        matches = self.write("matches.jsonl", rows_jsonl())
        evidence = self.generate(matches)
        expected = sha256_hex(matches.read_bytes())
        self.assertEqual(evidence["modes"][0]["matches_sha256"], expected)
        self.assertEqual(evidence["schema_version"], 2)
        self.assertEqual(evidence["modes"][0]["card_mode"], "none")

    def test_a_sharded_run_hashes_the_concatenation(self):
        first = self.write("a.jsonl", rows_jsonl(blocks=1))
        # Shards must cover *distinct* global blocks; reusing block 0 in a second
        # shard is a duplicate, not a second shard.
        second = self.write("b.jsonl", rows_jsonl(blocks=1, first_seed=200, block_offset=1))
        evidence = self.generate([first, second])
        expected = sha256_hex(first.read_bytes() + second.read_bytes())
        self.assertEqual(evidence["modes"][0]["matches_sha256"], expected)
        self.assertEqual(len(evidence["modes"][0]["matches_paths"]), 2)

    def test_duplicate_block_arm_seat_rows_are_rejected(self):
        text = rows_jsonl() + json.dumps({
            "block_index": 0, "seed": 120, "arm_id": "candidate", "candidate_seat": 0,
        }) + "\n"
        matches = self.write("dup.jsonl", text)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.generate(matches)

    def test_unverified_card_modes_are_rejected(self):
        matches = self.write("matches.jsonl", rows_jsonl())
        with self.assertRaisesRegex(ValueError, "not verified"):
            self.generate(matches, card_mode="experimental_pool")

    def test_verified_spellings_are_normalised(self):
        self.assertEqual(normalise_card_mode("verified_basic_2p"), "verified_basic")
        self.assertEqual(normalise_card_mode("verified"), "verified_basic")
        self.assertEqual(normalise_card_mode("none"), "none")
        matches = self.write("matches.jsonl", rows_jsonl())
        evidence = self.generate(matches, card_mode="verified_basic_2p")
        self.assertEqual(evidence["modes"][0]["card_mode"], "verified_basic")

    def test_no_matches_file_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "at least one"):
            self.generate([])

    def test_checks_file_digest_is_recorded_when_bound(self):
        matches = self.write("matches.jsonl", rows_jsonl())
        checks = self.write("checks.json", json.dumps({"schema_version": 2}))
        evidence = self.generate(matches, checks=checks)
        self.assertEqual(
            evidence["modes"][0]["checks_sha256"], sha256_hex(checks.read_bytes()))
        self.assertEqual(evidence["modes"][0]["checks_path"], str(checks))

    def test_the_evidence_never_contains_a_declared_scale(self):
        # Regression for the review: the old format let a human type
        # `games_per_arm: 1000`. The generated evidence must not carry it.
        matches = self.write("matches.jsonl", rows_jsonl())
        evidence = self.generate(matches)
        text = json.dumps(evidence)
        for forbidden in ("games_per_arm", "anomalies", "replay_mismatches",
                          "legal_action_violations"):
            self.assertNotIn(forbidden, text)



class AutoGateWorkflowContractTests(unittest.TestCase):
    """Regression guard: heavy jobs are tiered outside the default PR path."""

    @staticmethod
    def workflow(name):
        return (Path(__file__).resolve().parents[1] /
                ".github" / "workflows" / name).read_text(encoding="utf-8")

    def test_g0_fallback_dispatcher_and_manual_dispatch_are_both_supported(self):
        content = self.workflow("g0-gate.yml")
        self.assertNotIn("  schedule:", content)
        self.assertIn("  workflow_dispatch:", content)
        self.assertNotIn("  pull_request:", content)
        self.assertNotIn("  push:", content)
        self.assertIn("  cancel-in-progress: false", content)

    def test_g0_inputs_are_used_without_schedule_branch(self):
        content = self.workflow("g0-gate.yml")
        for env_name, input_name in (
            ("EPISODES", "episodes"),
            ("DATASET_SHARDS", "dataset_shards"),
            ("DATASET_POLICY", "dataset_policy"),
            ("DATASET_SEED_START", "dataset_seed_start"),
            ("TRAIN_RANGE", "train_range"),
            ("VALIDATION_RANGE", "validation_range"),
            ("TEST_RANGE", "test_range"),
            ("PLAYERS", "players"),
            ("BLOCKS", "blocks"),
            ("EVAL_SEED_START", "eval_seed_start"),
            ("CANDIDATE", "candidate"),
            ("BASELINE", "baseline"),
            ("OPPONENT", "opponent"),
            ("CARDS", "cards"),
            ("EXTRA", "extra"),
            ("SEARCH_MODE", "search_mode"),
            ("DECISION_BUDGET_MS", "decision_budget_ms"),
        ):
            with self.subTest(name=env_name):
                self.assertIn(f"{env_name}: ${{{{ inputs.{input_name} }}}}", content)
        self.assertNotIn("schedule", content)
        self.assertIn("--trusted-current-run", content)
        self.assertIn('test "$SEARCH_MODE" == "simulation-capped"', content)
        self.assertIn('test "$DECISION_BUDGET_MS" -eq 0', content)

    def test_six_mode_inputs_are_used_without_schedule_branch(self):
        content = self.workflow("mode-verification.yml")
        self.assertNotIn("  schedule:", content)
        self.assertIn("  workflow_dispatch:", content)
        self.assertNotIn("  pull_request:", content)
        self.assertNotIn("  push:", content)
        for env_name, input_name in (
            ("SEEDS", "seeds"),
            ("SEED_START", "seed_start"),
            ("POLICY", "policy"),
        ):
            with self.subTest(name=env_name):
                expected = f"{env_name}: ${{{{ inputs.{input_name} }}}}"
                self.assertEqual(content.count(expected), 2)
        self.assertNotIn("schedule", content)
        self.assertIn("needs.verify.result", content)
        self.assertIn("if: always()", content)

    def test_heavy_cardless_workflows_do_not_run_per_push(self):
        for name in ("g0-gate.yml", "mode-verification.yml"):
            with self.subTest(workflow=name):
                content = self.workflow(name)
                self.assertNotIn("  push:", content)
                self.assertNotIn("  schedule:", content)
                self.assertIn("  workflow_dispatch:", content)

    def test_browser_workflow_runs_automatically_for_web_paths_only(self):
        content = self.workflow("web-e2e.yml")
        lines = content.splitlines()
        start = lines.index("  pull_request:")
        block = []
        for line in lines[start + 1:]:
            if line and not line.startswith("    "):
                break
            block.append(line)
        trigger = "\n".join(block)
        self.assertIn("    paths:", trigger)
        for path in ("web/**", "src/web.rs", "src/web/**", "tests/e2e/**", "package.json"):
            self.assertIn(f"      - '{path}'", trigger)
        self.assertNotIn("types: [labeled]", trigger)
        self.assertNotIn("labels.*.name", content)
        self.assertIn("  workflow_dispatch:", content)
        self.assertIn("gh workflow run web-e2e.yml --ref <branch>", content)

    def test_web_e2e_skips_drafts_and_cancels_superseded_pushes(self):
        content = self.workflow("web-e2e.yml")
        self.assertIn(
            "types: [opened, synchronize, reopened, ready_for_review]", content
        )
        self.assertIn(
            "if: ${{ !(github.event_name == 'pull_request' && (github.event.pull_request.draft == true || startsWith(github.head_ref, 'arena/'))) && !(github.event_name == 'workflow_run' && !(github.event.workflow_run.event == 'pull_request' && github.event.workflow_run.conclusion == 'success' && github.event.workflow_run.head_repository.full_name == github.repository && startsWith(github.event.workflow_run.head_branch, 'arena/'))) }}",
            content,
        )
        self.assertIn(
            "group: web-e2e-${{ github.event.pull_request.number || github.event.workflow_run.pull_requests[0].number || github.ref }}",
            content,
        )
        self.assertIn("cancel-in-progress: true", content)

    def test_web_e2e_runs_on_nightly_not_on_every_main_push(self):
        content = self.workflow("web-e2e.yml")
        self.assertNotIn("  push:", content)
        self.assertIn("  schedule:\n    - cron: '0 19 * * *'\n", content)
        self.assertIn("  workflow_dispatch:", content)

    def test_full_game_runs_with_web_e2e_nightly_and_on_dispatch(self):
        content = self.workflow("web-e2e.yml")
        self.assertIn("  schedule:\n    - cron: '0 19 * * *'\n", content)
        self.assertIn("  workflow_dispatch:", content)
        self.assertIn("node --test tests/e2e/full-game.cjs", content)

    def test_long_running_ai_comparisons_are_not_unconditionally_push_triggered(self):
        content = self.workflow("paired-eval.yml")
        self.assertIn("  workflow_dispatch:", content)
        self.assertNotIn("  push:", content)


if __name__ == "__main__":
    unittest.main()
