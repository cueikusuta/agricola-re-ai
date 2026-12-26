"""Regression contract: data/bga-card-specs-only changes also run Rust unit tests."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class DataSpecsUnitTestContract(unittest.TestCase):
    def setUp(self):
        self.script = (ROOT / "scripts/run_spec_tests.py").read_text(encoding="utf-8")

    def test_spec_test_runner_runs_lib_unit_tests(self):
        self.assertIn('"--lib"', self.script)
        self.assertIn('"--locked"', self.script)

    def test_spec_test_runner_runs_spec_integration_tests(self):
        self.assertIn('"--test"', self.script)


if __name__ == "__main__":
    unittest.main()
