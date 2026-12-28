import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
CI_WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"
HEAD = "a" * 40
OTHER_HEAD = "b" * 40


def main_batch_script() -> str:
    lines = CI_WORKFLOW.read_text(encoding="utf-8").splitlines()
    id_index = next(i for i, line in enumerate(lines) if line.strip() == "id: main_batch")
    run_index = next(
        i for i in range(id_index, len(lines)) if lines[i].strip() == "run: |"
    )
    block = []
    for line in lines[run_index + 1:]:
        if line.strip() and not line.startswith(" " * 10):
            break
        block.append(line[10:] if line.strip() else "")
    return "\n".join(block).rstrip() + "\n"


def run_decision(response: str, *, head: str = HEAD, api_exit: int = 0):
    script = main_batch_script()
    with tempfile.TemporaryDirectory() as tmp:
        tmp_path = Path(tmp)
        fake_bin = tmp_path / "bin"
        fake_bin.mkdir()
        (fake_bin / "gh").write_text(
            "#!/usr/bin/env bash\n"
            'printf "%s\\n" "$*" >> "$GH_LOG"\n'
            'if [ "${GH_EXIT:-0}" != "0" ]; then echo "api failed" >&2; exit "${GH_EXIT}"; fi\n'
            'cat "$GH_RESPONSE"\n',
            encoding="utf-8",
        )
        os.chmod(fake_bin / "gh", 0o755)
        (fake_bin / "python3").write_text(
            "#!/usr/bin/env bash\nexec \"$PYTHON_EXE\" \"$@\"\n", encoding="utf-8"
        )
        os.chmod(fake_bin / "python3", 0o755)
        (tmp_path / "step.sh").write_text(script, encoding="utf-8")
        response_file = tmp_path / "response.json"
        response_file.write_text(response, encoding="utf-8")
        output_file = tmp_path / "github_output"
        log_file = tmp_path / "gh.log"
        env = os.environ.copy()
        env.update(
            PATH=str(fake_bin) + os.pathsep + env.get("PATH", ""),
            GITHUB_OUTPUT=str(output_file),
            GITHUB_REPOSITORY="cueikusuta/agricola-re-ai",
            GITHUB_SHA=head,
            GH_LOG=str(log_file),
            GH_RESPONSE=str(response_file),
            GH_EXIT=str(api_exit),
            PYTHON_EXE=sys.executable,
        )
        result = subprocess.run(
            ["bash", str(tmp_path / "step.sh")],
            cwd=tmp_path,
            env=env,
            capture_output=True,
            text=True,
        )
        outputs = {}
        if output_file.exists():
            for line in output_file.read_text(encoding="utf-8").splitlines():
                key, _, value = line.partition("=")
                outputs[key] = value
        log = log_file.read_text(encoding="utf-8") if log_file.exists() else ""
        return result, outputs, log


def response(*runs):
    import json

    return json.dumps({"workflow_runs": list(runs)})


class MainBatchDecisionTests(unittest.TestCase):
    def test_same_head_success_skips_heavy_jobs(self):
        result, outputs, log = run_decision(
            response({"head_sha": HEAD, "conclusion": "success"})
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs.get("needed"), "false")
        self.assertIn("status=completed", log)
        self.assertIn("event=schedule", log)
        self.assertIn("branch=main", log)
        self.assertNotIn("status=success", log)

    def test_latest_failure_on_same_head_runs_again(self):
        result, outputs, _ = run_decision(
            response({"head_sha": HEAD, "conclusion": "failure"})
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs.get("needed"), "true")

    def test_latest_cancellation_on_same_head_runs_again(self):
        result, outputs, _ = run_decision(
            response({"head_sha": HEAD, "conclusion": "cancelled"})
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs.get("needed"), "true")

    def test_changed_head_runs_even_after_success(self):
        result, outputs, _ = run_decision(
            response({"head_sha": OTHER_HEAD, "conclusion": "success"})
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs.get("needed"), "true")

    def test_no_previous_schedule_run_runs(self):
        result, outputs, _ = run_decision(response())
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs.get("needed"), "true")

    def test_api_error_falls_open_to_full_verification(self):
        result, outputs, _ = run_decision(
            response({"head_sha": HEAD, "conclusion": "success"}), api_exit=1
        )
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(outputs.get("needed"), "true")

    def test_workflow_triggers_keep_pr_and_dispatch_and_drop_main_push(self):
        text = CI_WORKFLOW.read_text(encoding="utf-8")
        self.assertIn("branches: [develop]", text)
        self.assertNotIn("branches: [main, develop]", text)
        self.assertIn("schedule:", text)
        self.assertIn("  pull_request:", text)
        self.assertIn("  merge_group:", text)
        self.assertIn("  workflow_dispatch:", text)


if __name__ == "__main__":
    unittest.main()
