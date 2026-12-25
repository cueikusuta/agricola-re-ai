import re
import unittest
from pathlib import Path


ROOT = Path(__file__).resolve().parents[1]
PER_CARD = ROOT / "src/cards/per_card"
LEGACY = {
    "A010.rs", "A036.rs", "A099.rs", "B014.rs", "B015.rs", "B031.rs",
    "B043.rs", "B044.rs", "B069.rs", "B078.rs", "C053.rs", "D016.rs", "D036.rs",
    "D067.rs", "D069.rs", "D119.rs", "E131.rs", "E133.rs", "E152.rs",
}


class PerCardHygieneTests(unittest.TestCase):
    def test_per_card_stems_have_no_case_collisions(self):
        seen = {}
        for path in sorted(PER_CARD.glob("*.rs")):
            key = path.stem.lower()
            self.assertNotIn(
                key, seen, f"Case collision between {seen.get(key)} and {path.name}"
            )
            seen[key] = path.name

    def test_no_new_non_lowercase_per_card_filenames(self):
        mixed = {p.name for p in PER_CARD.glob("*.rs") if p.name != p.name.lower()}
        self.assertLessEqual(
            mixed, LEGACY, f"Use lowercase per_card filenames for {sorted(mixed - LEGACY)}"
        )

    def test_pending_default_resolution_has_no_wildcard_fallback(self):
        source = (ROOT / "src/pending.rs").read_text(encoding="utf-8")
        start = source.index("pub fn default_resolution(&self)")
        end = source.index("\n    }", start)
        body = re.sub(r"//[^\n]*", "", source[start:end])
        match = re.search(r"\bmatch\s+self\s*\{", body)
        self.assertIsNotNone(match)
        depth = 1
        for token in re.finditer(r"[{}]|\b_\s*=>", body[match.end():]):
            if token.group() == "{":
                depth += 1
            elif token.group() == "}":
                depth -= 1
                if depth == 0:
                    return
            elif depth == 1:
                self.fail("default_resolution must explicitly match each pending kind")
        self.fail("Unclosed match self in default_resolution")
