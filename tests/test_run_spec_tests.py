from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts import run_spec_tests


class SpecTestSelection(unittest.TestCase):
    def setUp(self):
        directory = TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.tests = Path(directory.name)

    def test_new_targets_in_stable_order(self):
        (self.tests / "z.rs").write_text('root.join("bga-card-specs");' * 2)
        (self.tests / "a.rs").write_text('include_str!("../data/bga-card-specs/A.json");')
        (self.tests / "other.rs").write_text("  //! data/bga-card-specs/A.json")
        self.assertEqual(run_spec_tests.test_args(self.tests), ["--test", "a", "--test", "z"])

    def test_shared_module_expands_coverage(self):
        (self.tests / "common").mkdir()
        (self.tests / "common/mod.rs").write_text('const DIR: &str = "bga-card-specs";')
        self.assertEqual(run_spec_tests.test_args(self.tests), ["--tests"])

    def test_no_targets_is_an_error(self):
        with self.assertRaises(RuntimeError):
            run_spec_tests.test_args(self.tests)
