"""A manual data-only CI input must never decide its own eligibility."""
from pathlib import Path
import os
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW = ROOT / ".github" / "workflows" / "ci.yml"
HEAD = "a" * 40
PARENT = "b" * 40
MAIN = "c" * 40

MOCKS = r"""
git() {
  case "$1" in
    rev-parse) printf '%s\n' "$TEST_HEAD" ;;
    cat-file) [[ "$CASE" != missing_parent ]] ;;
    show)
      case "$3" in
        --format=%P)
          if [[ "$CASE" == merge ]]; then printf '%s %s\n' "$TEST_PARENT" "$TEST_MAIN"
          elif [[ "$CASE" == bad_parent ]]; then echo invalid
          else echo "$TEST_PARENT"; fi ;;
        --format=%ae)
          if [[ "$CASE" == human ]]; then echo human@example.invalid
          else echo '41898282+github-actions[bot]@users.noreply.github.com'; fi ;;
        --format=%s) echo 'chore(ledger): 台帳の implementation_status をコード実態へ機械同期' ;;
        *) return 97 ;;
      esac ;;
    diff)
      case "$2" in
        --name-only)
          if [[ "$CASE" == source_change ]]; then echo src/model.rs; fi ;;
        --summary)
          if [[ "$CASE" == mode_change ]]; then echo 'mode change'; fi ;;
        *) return 97 ;;
      esac ;;
    *) return 97 ;;
  esac
}
gh() {
  [[ "$CASE" != api_failure ]] || return 42
  case "$2" in
    */git/ref/heads/main) echo "$TEST_MAIN" ;;
    */compare/*)
      if [[ "$CASE" == divergent ]]; then printf 'diverged\t%s\n' "$TEST_PARENT"
      elif [[ "$CASE" == wrong_merge_base ]]; then printf 'ahead\t%s\n' "$TEST_HEAD"
      else printf 'ahead\t%s\n' "$TEST_PARENT"; fi ;;
    *) return 97 ;;
  esac
}
python3() {
  [[ "$1" == scripts/sync_card_ledger.py && "$2" == --verify-generated-commit && "$3" == "$TEST_HEAD" ]] || return 97
  echo verifier >> "$TEST_LOG"
  [[ "$CASE" != non_status ]]
}
"""

def guard_shell(workflow):
    match = re.search(
        r"(?ms)^      - name: Verify status-only ledger dispatch commit\n"
        r".*?^        run: \|\n(.*?)(?=^      - |^      #)",
        workflow,
    )
    if match is None:
        raise AssertionError("missing exact guard step")
    return "\n".join(line[10:] for line in match.group(1).splitlines())


class LedgerDataDispatchGuard(unittest.TestCase):
    def setUp(self):
        self.workflow = WORKFLOW.read_text(encoding="utf-8")
        self.shell = guard_shell(self.workflow)

    def run_case(self, case, ref="refs/heads/ledger-sync/auto", head=HEAD):
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / "output"
            log = Path(directory) / "log"
            env = dict(os.environ, CASE=case, GITHUB_REF=ref, GITHUB_SHA=head,
                       GITHUB_REPOSITORY="owner/repo", GITHUB_OUTPUT=str(output),
                       TEST_LOG=str(log), TEST_HEAD=HEAD, TEST_PARENT=PARENT,
                       TEST_MAIN=MAIN)
            result = subprocess.run(["bash", "-c", MOCKS + self.shell], env=env,
                                    text=True, capture_output=True, check=False)
            return (result.returncode, output.read_text() if output.exists() else "",
                    log.read_text() if log.exists() else "")

    def test_canonical_bot_requires_existing_status_verifier(self):
        self.assertEqual(self.run_case("ok"), (0, "verified=true\n", "verifier\n"))
        rc, output, log = self.run_case("non_status")
        self.assertNotEqual(rc, 0)
        self.assertEqual(output, "")
        self.assertEqual(log, "verifier\n")

    def test_untrusted_or_incomplete_cases_fail_before_verifier(self):
        cases = [
            ("ok", "refs/heads/arbitrary", HEAD),
            ("ok", "refs/heads/ledger-sync/auto", "not-a-sha"),
            ("ok", "refs/heads/ledger-sync/auto", MAIN),
            *[(case, "refs/heads/ledger-sync/auto", HEAD) for case in
              ("merge", "bad_parent", "missing_parent", "human", "api_failure",
               "divergent", "wrong_merge_base", "source_change", "mode_change")],
        ]
        for case, ref, head in cases:
            with self.subTest(case=case, ref=ref, head=head):
                rc, output, log = self.run_case(case, ref, head)
                self.assertNotEqual(rc, 0)
                self.assertEqual((output, log), ("", ""))

    def test_only_verified_output_can_select_data_only(self):
        for key in ("rust", "benchmark"):
            line = next(x for x in self.workflow.splitlines() if x.startswith(f"      {key}:"))
            self.assertIn("steps.verified_data_specs.outputs.verified != 'true'", line)
            self.assertNotIn("data_specs_only", line)
        data = next(x for x in self.workflow.splitlines() if x.startswith("      data_specs:"))
        self.assertIn("steps.verified_data_specs.outputs.verified == 'true'", data)
        self.assertNotIn("data_specs_only", data)


if __name__ == "__main__":
    unittest.main()
