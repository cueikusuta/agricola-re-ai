"""Check the Cargo, harness, and CI contracts for integration-test discovery."""

import posixpath
import re
import tomllib
import unittest
from fnmatch import fnmatchcase
from pathlib import Path, PurePosixPath

from scripts import run_spec_tests


ROOT = Path(__file__).resolve().parents[1]
WORKFLOWS = ROOT / ".github/workflows"
GENERATOR = "tests_harness/bundle_generator.rs"


def generator_settings():
    source = (ROOT / GENERATOR).read_text(encoding="utf-8")
    source = re.sub(r"//.*", "", source)
    count = re.search(r"\bconst\s+TEST_BUNDLE_COUNT\s*:\s*usize\s*=\s*(\d+)\s*;", source)
    names = re.search(r"\bconst\s+STANDALONE_TESTS\s*:[^=]+=\s*&\s*(\[.*?\])\s*;", source, re.S)
    if not count or not names:
        raise AssertionError(f"missing TEST_BUNDLE_COUNT or STANDALONE_TESTS in {GENERATOR}")
    # The quoted Rust stems also form a TOML array. Preserve duplicate entries.
    return int(count[1]), tomllib.loads("names = " + names[1])["names"]


def m8_targets(workflow):
    # Accept a folded YAML block or a single-line, space-separated value.
    lines = workflow.read_text(encoding="utf-8").splitlines()
    for i, line in enumerate(lines):
        match = re.fullmatch(r"( *)M8_TARGETS:\s*(.*)", line.split("#", 1)[0])
        if not match:
            continue
        value = match[2].strip()
        if value not in (">-", ">", "|-", "|"):
            yield from value.strip("'\"").split()
            continue
        for entry in lines[i + 1:]:
            entry = entry.split("#", 1)[0]
            if not entry.strip():
                continue
            if not entry.startswith(match[1] + " "):
                break
            yield from entry.split()


class IntegrationTestBundles(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.manifest = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))
        cls.count, cls.excluded = generator_settings()
        cls.targets = [
            (target["name"], posixpath.normpath(target["path"].replace("\\", "/")))
            for target in cls.manifest["test"]
        ]
        cls.harnesses = [
            (f"tests_bundle_{i}", f"tests_harness/bundle_{i}.rs") for i in range(cls.count)
        ]

    def test_manifest_targets_are_unique_and_classified(self):
        self.assertIs(self.manifest["package"]["autotests"], False)
        names = [name for name, _ in self.targets]
        paths = [path for _, path in self.targets]
        self.assertCountEqual(names, set(names))
        self.assertCountEqual(paths, set(paths))
        standalone = []
        for name, path in self.targets:
            if (name, path) in self.harnesses:
                continue
            with self.subTest(name=name, path=path):
                self.assertRegex(path, r"^tests/[^/]+\.rs$", "unclassified test target")
                self.assertEqual(name, PurePosixPath(path).stem)
                self.assertTrue((ROOT / path).is_file(), path)
                standalone.append(name)
        self.assertCountEqual(standalone, self.excluded)
        self.assertNotIn("test_bundle_generator", self.excluded)

    def test_ci_and_spec_targets_are_standalone(self):
        args = run_spec_tests.test_args(ROOT / "tests")
        # A reference in a shared module selects --tests instead of named targets.
        if args != ["--tests"]:
            self.assertEqual(args[::2], ["--test"] * len(args[1::2]))
            for name in args[1::2]:
                self.assert_standalone(name, "run_spec_tests.py")

        targets = []
        for workflow in ("ci.yml", "m8-evidence.yml"):
            for name in m8_targets(WORKFLOWS / workflow):
                self.assert_standalone(name, workflow)
                targets.append(name)
        self.assertTrue(targets, "missing M8_TARGETS in CI workflows")

    def assert_standalone(self, name, source):
        with self.subTest(source=source, target=name):
            self.assertIn((name, f"tests/{name}.rs"), self.targets)
            self.assertIn(name, self.excluded)

    def test_harnesses_match_bundle_count_and_targets(self):
        self.assertGreater(self.count, 0)
        self.assertCountEqual(
            [p.relative_to(ROOT).as_posix() for p in (ROOT / "tests_harness").glob("bundle_*.rs")],
            [GENERATOR, *(path for _, path in self.harnesses)],
        )
        for name, path in self.harnesses:
            self.assertIn((name, path), self.targets)
            source = (ROOT / path).read_text(encoding="utf-8")
            source = re.sub(r"//[^\n]*|/\*.*?\*/", "", source, flags=re.S)
            # Match the whole harness so a disabled or commented include cannot pass.
            include = re.fullmatch(
                r'\s*(?:#!\s*\[\s*allow\s*\([^)]*\)\s*\]\s*)*'
                r'include\s*!\s*\(\s*concat\s*!\s*\(\s*env\s*!\s*\(\s*"OUT_DIR"\s*\)'
                r'\s*,\s*"/([^"]+)"\s*,?\s*\)\s*\)\s*;\s*',
                source,
            )
            self.assertIsNotNone(include, path)
            self.assertEqual(include[1], f"{name}.rs", path)

    def test_script_tests_cover_generator(self):
        workflow = (WORKFLOWS / "script-tests.yml").read_text(encoding="utf-8")
        paths = re.search(r"^    paths:\s*\n((?:      .*\n)+)", workflow, re.M)
        self.assertIsNotNone(paths)
        patterns = re.findall(r"""^ +-\s+['"]?([^'"\s]+)""", paths[1], re.M)
        self.assertTrue(any(fnmatchcase(GENERATOR, p) for p in patterns), GENERATOR)


if __name__ == "__main__":
    unittest.main()
