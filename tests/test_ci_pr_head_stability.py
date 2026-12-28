import os
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest.mock import patch

from scripts import ci_pr_head_stability as stability

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"
HEAD = "a" * 40
OTHER_HEAD = "b" * 40


def gate_script() -> str:
    lines = WORKFLOW.read_text(encoding="utf-8").splitlines()
    name_index = next(
        i for i, line in enumerate(lines) if line.strip() == "- name: Require every applicable check to pass"
    )
    run_index = next(i for i in range(name_index, len(lines)) if lines[i].strip() == "run: |")
    block = []
    for line in lines[run_index + 1:]:
        if line.strip() and not line.startswith(" " * 10):
            break
        block.append(line[10:] if line.strip() else "")
    return "\n".join(block).rstrip() + "\n"


def run_script(response: str | None, *, head_sha: str = HEAD, error: Exception | None = None, delay: str = "0"):
    with tempfile.TemporaryDirectory() as tmp:
        output_file = Path(tmp) / "github_output"
        args = [
            "--repo",
            "owner/repo",
            "--pr-number",
            "7",
            "--head-sha",
            head_sha,
            "--delay",
            delay,
        ]
        with (
            patch.dict(os.environ, {"GITHUB_OUTPUT": str(output_file)}),
            patch.object(stability.time, "sleep") as sleep,
            patch.object(
                stability.subprocess,
                "check_output",
                return_value=response,
                side_effect=error,
            ),
        ):
            result = stability.main(args)
        outputs = {}
        if output_file.exists():
            for line in output_file.read_text(encoding="utf-8").splitlines():
                key, _, value = line.partition("=")
                outputs[key] = value
        return result, outputs, sleep


class PrHeadStabilityTests(unittest.TestCase):
    def test_current_head_continues(self):
        result, outputs, _ = run_script(HEAD + "\n")
        self.assertEqual(result, 0)
        self.assertEqual(outputs.get("stale"), "false")

    def test_moved_head_is_stale(self):
        result, outputs, _ = run_script(OTHER_HEAD + "\n")
        self.assertEqual(result, 0)
        self.assertEqual(outputs.get("stale"), "true")

    def test_delay_is_applied(self):
        result, _, sleep = run_script(HEAD, delay="30")
        self.assertEqual(result, 0)
        sleep.assert_called_once_with(30.0)

    def test_api_failure_fails_open(self):
        error = subprocess.CalledProcessError(1, ["gh", "api"])
        result, outputs, _ = run_script(None, error=error)
        self.assertEqual(result, 0)
        self.assertEqual(outputs.get("stale"), "false")

    def test_invalid_response_fails_open(self):
        result, outputs, _ = run_script("not-a-sha\n")
        self.assertEqual(result, 0)
        self.assertEqual(outputs.get("stale"), "false")

    def test_invalid_event_head_fails_open(self):
        result, outputs, _ = run_script(HEAD, head_sha="bad")
        self.assertEqual(result, 0)
        self.assertEqual(outputs.get("stale"), "false")


class PrHeadStabilityWorkflowTests(unittest.TestCase):
    def test_workflow_publishes_stale_output_and_gates_heavy_jobs(self):
        content = WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("stale: ${{ steps.pr_head_stability.outputs.stale || 'false' }}", content)
        self.assertIn("python3 scripts/ci_pr_head_stability.py", content)
        self.assertIn("--delay 30", content)
        self.assertIn("github.event.action == 'synchronize'", content)
        self.assertEqual(content.count("needs.changes.outputs.stale != 'true'"), 5)
        self.assertIn("  gate:\n    name: CI required\n    if: ${{ always() }}", content)
        self.assertIn("STALE: ${{ needs.changes.outputs.stale }}", content)

    def test_required_gate_rejects_stale_head(self):
        script = gate_script()
        env = {
            "CHANGES": "success",
            "RUST": "false",
            "DATA_SPECS": "false",
            "RUNTIME": "false",
            "BUILD_MODE": "single",
            "LINT": "skipped",
            "TEST": "skipped",
            "TEST_UNIT": "skipped",
            "TEST_INTEGRATION": "skipped",
            "PERFORMANCE": "skipped",
        }
        with tempfile.TemporaryDirectory() as tmp:
            gate = Path(tmp) / "gate.sh"
            gate.write_text(script, encoding="utf-8")
            fresh = subprocess.run(
                ["bash", str(gate)],
                env={**os.environ, **env, "STALE": "false"},
                capture_output=True,
                text=True,
            )
            self.assertEqual(fresh.returncode, 0, fresh.stderr)
            stale = subprocess.run(
                ["bash", str(gate)],
                env={**os.environ, **env, "STALE": "true"},
                capture_output=True,
                text=True,
            )
            self.assertNotEqual(stale.returncode, 0)
            self.assertIn("refusing to mark CI required as passed", stale.stdout)


if __name__ == "__main__":
    unittest.main()
