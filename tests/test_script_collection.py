from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

from scripts.run_script_tests import collect


class CollectionTests(unittest.TestCase):
    def test_misplaced_empty_and_below_floor(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(sys, "path", sys.path.copy()):
            root = Path(folder)
            (root / "scripts").mkdir()
            (root / "tests").mkdir()
            with self.assertRaisesRegex(ValueError, "only 0"):
                collect(root)
            file = root / "scripts/test_orphan_example.py"
            file.touch()
            with self.assertRaisesRegex(ValueError, "move tests"):
                collect(root)
            file.rename(root / "tests" / file.name)
            self.addCleanup(sys.modules.pop, file.stem, None)
            with self.assertRaisesRegex(ValueError, "no tests collected"):
                collect(root)
