"""Run Python support tests with the same collection checks locally and in CI."""
import argparse
import os
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]


def collect(root, minimum=40):
    misplaced = sorted((root / "scripts").rglob("test_*.py"))
    if misplaced:
        raise ValueError(f"move tests into tests/: {misplaced}")
    tests = root / "tests"
    modules = sorted(tests.rglob("test_*.py"))
    suite = unittest.TestSuite()
    for path in modules:
        if path.parent != tests or not path.stem.isidentifier():
            raise ValueError(f"expected tests/test_<name>.py: {path}")
        cases = unittest.TestLoader().discover(str(tests), pattern=path.name)
        if not cases.countTestCases():
            raise ValueError(f"no tests collected: {path}")
        suite.addTests(cases)
    count = suite.countTestCases()
    if count < minimum:
        raise ValueError(f"only {count} tests collected, expected at least {minimum}")
    return suite


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("-v", "--verbose", action="store_true")
    args = parser.parse_args()
    os.chdir(ROOT)
    sys.path.insert(0, str(ROOT))
    try:
        suite = collect(ROOT)
    except ValueError as error:
        parser.error(str(error))
    result = unittest.TextTestRunner(verbosity=2 if args.verbose else 1).run(suite)
    if not result.wasSuccessful():
        # TEMPORARY diagnostic: the step log is not reachable from the agent
        # sandbox, so surface the failing tests as a check-run annotation.
        names = [str(test) for test, _ in result.failures + result.errors]
        print("::error title=script-test-failures::" + " | ".join(names)[:900])
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
