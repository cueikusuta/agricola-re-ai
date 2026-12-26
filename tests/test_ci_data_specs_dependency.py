"""Data-only Rust checks must run despite intentionally skipped Rust lint."""
import ast
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parents[1]


def load_test_job_predicate(workflow):
    block = re.search(r"(?ms)^  test:\n(.*?)(?=^  [a-z-]+:\n)", workflow)
    if not block:
        raise AssertionError("missing monolithic test job")
    condition = re.search(r"(?m)^    if: \$\{\{ (.*?) \}\}$", block.group(1))
    if not condition:
        raise AssertionError("missing test eligibility condition")
    expression = condition.group(1)
    # Otherwise Actions injects success(), suppressing skipped dependencies.
    if "!cancelled()" not in expression:
        raise AssertionError("data-only check needs an explicit status function")
    fields = {
        "needs.changes.result": "changes",
        "needs.changes.outputs.rust": "rust",
        "needs.changes.outputs.build_mode": "mode",
        "needs.changes.outputs.data_specs": "data_specs",
        "needs.lint.result": "lint",
        "!cancelled()": "(not cancelled)",
    }
    for original, name in fields.items():
        expression = expression.replace(original, name)
    expression = expression.replace("&&", " and ").replace("||", " or ")
    tree = ast.parse(expression.strip(), mode="eval")
    allowed = (
        ast.Expression, ast.BoolOp, ast.And, ast.Or, ast.UnaryOp, ast.Not,
        ast.Compare, ast.Eq, ast.NotEq, ast.Name, ast.Load, ast.Constant,
    )
    if any(not isinstance(node, allowed) for node in ast.walk(tree)):
        raise AssertionError("unexpected test eligibility expression")
    return compile(tree, "<test eligibility>", "eval")


class DataSpecsDependencyContract(unittest.TestCase):
    def setUp(self):
        workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
        self.condition = load_test_job_predicate(workflow)

    def test_only_applicable_successful_or_intentionally_skipped_lint(self):
        cases = [
            # changes, rust, mode, data_specs, lint, cancelled, expected
            ("success", "false", "single", "true", "skipped", False, True),
            ("success", "false", "single", "false", "skipped", False, False),
            ("success", "false", "single", "true", "failure", False, False),
            ("success", "false", "single", "true", "cancelled", False, False),
            ("success", "false", "single", "true", "skipped", True, False),
            ("failure", "false", "single", "true", "skipped", False, False),
            ("success", "true", "single", "false", "success", False, True),
            ("success", "true", "single", "true", "success", False, True),
            ("success", "true", "single", "true", "skipped", False, False),
            ("success", "true", "single", "false", "failure", False, False),
            ("success", "true", "split", "true", "success", False, False),
            ("success", "true", "split3", "false", "success", False, False),
            ("cancelled", "true", "single", "true", "success", False, False),
        ]
        for changes, rust, mode, data_specs, lint, cancelled, expected in cases:
            with self.subTest(changes=changes, rust=rust, mode=mode, data_specs=data_specs,
                              lint=lint, cancelled=cancelled):
                actual = eval(self.condition, {"__builtins__": {}}, {
                    "changes": changes, "rust": rust, "mode": mode,
                    "data_specs": data_specs, "lint": lint, "cancelled": cancelled,
                })
                self.assertIs(actual, expected)


if __name__ == "__main__":
    unittest.main()
