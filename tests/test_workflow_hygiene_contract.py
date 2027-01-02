"""Contract: one-off measurement and probe workflows stay off main."""
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]
WORKFLOW_DIR = ROOT / ".github" / "workflows"

# Workflows used for a single measurement, diagnostic, or scratch probe belong
# on a throwaway branch. Committed to main they stay in the Actions registry
# and keep costing runner minutes every time someone dispatches them again.
FORBIDDEN_FILE_TOKENS = {
    "bench",
    "debug",
    "diag",
    "diagnostics",
    "experiment",
    "measure",
    "probe",
    "scratch",
    "temp",
    "temporary",
    "tmp",
}

FORBIDDEN_NAME_WORDS = (
    "(temporary)",
    "scratch",
    "probe",
    "diagnostic",
    "experiment",
    "measure",
    "bench",
)


def workflow_files():
    return sorted(WORKFLOW_DIR.glob("*.yml"))


def file_tokens(path):
    return set(re.split(r"[^a-z0-9]+", path.stem.lower()))


def workflow_name(path):
    text = path.read_text(encoding="utf-8")
    match = re.search(r"^name:\s*(.+)$", text, re.M)
    return match.group(1).strip().strip("'\"").lower() if match else ""


class WorkflowHygieneContract(unittest.TestCase):
    def test_workflow_directory_is_present(self):
        self.assertTrue(workflow_files(), "no workflow files found")

    def test_no_temporary_workflow_files_are_committed(self):
        offenders = {
            path.name: sorted(file_tokens(path) & FORBIDDEN_FILE_TOKENS)
            for path in workflow_files()
            if file_tokens(path) & FORBIDDEN_FILE_TOKENS
        }
        self.assertEqual(
            {},
            offenders,
            "move one-off probe workflows off main before committing",
        )

    def test_no_temporary_workflow_names_are_committed(self):
        offenders = {}
        for path in workflow_files():
            name = workflow_name(path)
            hits = [word for word in FORBIDDEN_NAME_WORDS if word in name]
            if hits:
                offenders[path.name] = hits
        self.assertEqual(
            {},
            offenders,
            "rename one-off probe workflows before committing them",
        )


if __name__ == "__main__":
    unittest.main()
