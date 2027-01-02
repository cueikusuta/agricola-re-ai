"""Inventory contract for web E2E test selection and duration coverage.

``scripts/select-e2e-tests.cjs`` picks ``tests/e2e/*.test.cjs`` files for a pull
request by matching the ``-``-delimited card id token in the file name, plus the
``CARD_TEST_FILES`` table for cards whose coverage lives in a batch file named
without their card id, and ``scripts/e2e-durations.json`` is the duration table
read by ``scripts/run-web-e2e-workers.cjs``. Both tables have to cover the
current ``tests/e2e`` tree: a test file missing from the duration table silently
falls back to the default weight, and a card whose E2E coverage lives in a file
named without its card id must still be selected when only that card changes.
"""
from pathlib import Path
import json
import re
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts" / "select-e2e-tests.cjs"
DURATIONS = ROOT / "scripts" / "e2e-durations.json"
E2E_DIR = ROOT / "tests" / "e2e"
SPECS_DIR = ROOT / "data" / "bga-card-specs"
LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
CARD_ID = re.compile(r"^[A-E]\d{3}$")

def test_files():
    return sorted(f"tests/e2e/{path.name}" for path in E2E_DIR.glob("*.test.cjs"))


def card_tokens(test_file):
    stem = Path(test_file).name[: -len(".test.cjs")]
    return {part.upper() for part in stem.split("-") if CARD_ID.match(part.upper())}


def card_universe():
    specs = {path.stem for path in SPECS_DIR.glob("*.json")}
    ledger = {
        line.split(",")[0].strip()
        for line in LEDGER.read_text(encoding="utf-8").splitlines()[1:]
        if line.strip()
    }
    return specs, ledger


def parse_outputs(text):
    outputs = {}
    lines = text.splitlines()
    index = 0
    while index < len(lines):
        line = lines[index]
        if "<<" in line:
            key, delimiter = line.split("<<", 1)
            value = []
            index += 1
            while lines[index] != delimiter:
                value.append(lines[index])
                index += 1
            outputs[key] = "\n".join(value)
        elif "=" in line:
            key, value = line.split("=", 1)
            outputs[key] = value
        index += 1
    return outputs


def run_selector(changed, *extra):
    with tempfile.TemporaryDirectory() as folder:
        changed_file = Path(folder) / "changed.txt"
        changed_file.write_text("\n".join(changed) + "\n", encoding="utf-8")
        output_file = Path(folder) / "github-output.txt"
        subprocess.run(
            [
                "node", str(SCRIPT),
                "--root", str(ROOT),
                "--changed-file", str(changed_file),
                "--github-output", str(output_file),
                *extra,
            ],
            cwd=ROOT, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True, check=True,
        )
        return parse_outputs(output_file.read_text(encoding="utf-8"))


class DurationTableCoverageTest(unittest.TestCase):
    def setUp(self):
        table = json.loads(DURATIONS.read_text(encoding="utf-8"))
        self.files = table["files"]

    def test_every_e2e_test_file_has_a_duration_entry(self):
        missing = [name for name in test_files() if name not in self.files]
        self.assertEqual(
            missing, [],
            "tests/e2e file missing from scripts/e2e-durations.json: %s\n"
            "register them at the table median with "
            "`node scripts/update-e2e-durations.cjs --fill-missing`" % missing,
        )

    def test_duration_table_lists_no_deleted_test_file(self):
        stale = sorted(name for name in self.files if not (ROOT / name).exists())
        self.assertEqual(
            stale, [],
            "scripts/e2e-durations.json lists files that no longer exist: %s" % stale,
        )

    def test_duration_values_are_non_negative_numbers(self):
        for name, value in self.files.items():
            with self.subTest(file=name):
                self.assertIsInstance(value, (int, float))
                self.assertGreaterEqual(value, 0)


class CardSelectionMappingTest(unittest.TestCase):
    def setUp(self):
        self.specs, self.ledger = card_universe()
        self.tests = test_files()
        self.named = {}
        for name in self.tests:
            for token in card_tokens(name):
                self.named.setdefault(token, []).append(name)

    def test_every_card_spec_file_uses_the_selectable_id_pattern(self):
        names = sorted(path.name for path in SPECS_DIR.glob("*.json"))
        bad = [name for name in names if not re.match(r"^[A-E]\d{3}\.json$", name)]
        self.assertEqual(bad, [], "spec files the selector cannot match: %s" % bad)

    def test_every_ledger_card_id_uses_the_selectable_id_pattern(self):
        bad = sorted(card for card in self.ledger if not CARD_ID.match(card))
        self.assertEqual(bad, [], "ledger ids the selector cannot match: %s" % bad)

    def test_spec_cards_and_ledger_cards_are_the_same_set(self):
        self.assertEqual(sorted(self.specs - self.ledger), [])
        self.assertEqual(sorted(self.ledger - self.specs), [])

    def test_test_file_card_tokens_belong_to_known_cards(self):
        known = self.specs | self.ledger
        unknown = sorted(
            (token, self.named[token]) for token in self.named if token not in known
        )
        self.assertEqual(unknown, [], "card tokens naming no card: %s" % unknown)

    def test_selector_selects_every_card_named_test(self):
        changed = [f"data/bga-card-specs/{card.lower()}.json" for card in sorted(self.specs)]
        outputs = run_selector(changed)
        self.assertEqual(outputs["mode"], "selected")
        selected = sorted(filter(None, outputs["files"].splitlines()))
        expected = set(self.named_files())
        for covering in self.unnamed_coverage().values():
            expected.update(covering)
        self.assertEqual(selected, sorted(expected))

    def test_ledger_rows_select_matching_card_named_tests(self):
        cards = ["A002", "D092", "E025"]
        outputs = run_selector([str(LEDGER.relative_to(ROOT)).replace("\\", "/")],
                               "--ledger-cards", ",".join(cards))
        self.assertEqual(outputs["mode"], "selected")
        expected = sorted({
            name for card in cards for name in self.named.get(card, [])
        })
        self.assertTrue(expected)
        self.assertEqual(sorted(outputs["files"].splitlines()), expected)

    def test_selector_selects_unnamed_coverage_for_card_spec_change(self):
        coverage = self.unnamed_coverage()
        self.assertTrue(coverage, "expected at least one card covered only by batch tests")
        for card, covering in coverage.items():
            with self.subTest(card=card):
                outputs = run_selector([f"data/bga-card-specs/{card.lower()}.json"])
                selected = sorted(filter(None, outputs["files"].splitlines()))
                self.assertEqual(outputs["mode"], "selected")
                self.assertEqual(
                    selected, sorted(covering),
                    "card %s is covered only by unnamed test(s) %s; the selector "
                    "must select exactly those when only that card changes" % (card, covering),
                )

    def test_batch_covered_cards_select_card_batch1_web(self):
        batch = "tests/e2e/card-batch1-web.test.cjs"
        for card in ("B048", "C061", "C120", "D108"):
            with self.subTest(card=card):
                outputs = run_selector([f"data/bga-card-specs/{card.lower()}.json"])
                self.assertEqual(outputs["mode"], "selected")
                self.assertEqual(sorted(outputs["files"].splitlines()), [batch])

    def test_card_without_e2e_coverage_selects_no_test(self):
        coverage = self.unnamed_coverage()
        bare = sorted(
            card for card in self.specs
            if card not in self.named and card not in coverage
        )
        self.assertTrue(bare, "expected at least one card without E2E coverage")
        outputs = run_selector([f"data/bga-card-specs/{bare[0].lower()}.json"])
        self.assertEqual(outputs["mode"], "none")
        self.assertEqual(outputs["files"], "")
        self.assertIn("no e2e test file", outputs["reason"])

    def unnamed_coverage(self):
        coverage = {}
        for card in sorted(self.specs):
            if card in self.named:
                continue
            pattern = re.compile(r"(?<![A-Za-z0-9])" + card + r"(?![A-Za-z0-9])", re.IGNORECASE)
            covering = [
                name for name in self.tests
                if not card_tokens(name)
                and pattern.search((ROOT / name).read_text(encoding="utf-8"))
            ]
            if covering:
                coverage[card] = covering
        return coverage

    def named_files(self):
        return {name for names in self.named.values() for name in names}


if __name__ == "__main__":
    unittest.main()
