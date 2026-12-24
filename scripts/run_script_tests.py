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
        # DIAGNOSTIC (temporary): surface the failing test ids as a check
        # annotation, because the sandbox cannot read the Actions log body.
        details = []
        for kind, (case, trace) in (
            [("FAIL", item) for item in result.failures]
            + [("ERROR", item) for item in result.errors]
        ):
            last = [line for line in trace.strip().splitlines() if line.strip()][-1]
            details.append(f"{kind} {case.id()} :: {last}")
        message = " | ".join(details)[:900]
        print(f"::error title=python-unittest-failures::{message}", flush=True)
    return 0 if result.wasSuccessful() else 1


if __name__ == "__main__":
    sys.exit(main())
