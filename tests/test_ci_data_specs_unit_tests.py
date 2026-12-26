"""Regression contract: data/bga-card-specs-only changes also run Rust unit tests."""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]


class DataSpecsUnitTestContract(unittest.TestCase):
    def setUp(self):
        self.workflow = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")

    def test_data_specs_path_runs_lib_unit_tests(self):
        self.assertIn(
            "      - name: Run data-spec Rust unit tests\n"
            "        if: ${{ needs.changes.outputs.rust != 'true' && needs.changes.outputs.data_specs == 'true' }}\n"
            "        run: cargo nextest run --cargo-profile ci-test --locked --lib\n",
            self.workflow,
        )

    def test_data_specs_path_runs_spec_integration_tests(self):
        self.assertIn(
            "      - name: Run data-spec Rust integration tests\n"
            "        if: ${{ needs.changes.outputs.rust != 'true' && needs.changes.outputs.data_specs == 'true' }}\n"
            "        run: python3 scripts/run_spec_tests.py\n",
            self.workflow,
        )


if __name__ == "__main__":
    unittest.main()
