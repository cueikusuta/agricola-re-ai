"""Regression tests for the token-skipping ``strip_cfg_test_and_comments`` scanner."""
import unittest

from scripts.analyze_card_unlocks import strip_cfg_test_and_comments


class StripCfgTestAndCommentsTests(unittest.TestCase):
    def test_raw_identifier_is_left_untouched(self):
        code = "fn real() {\n    let r#type = 1;\n    let _ = r#type;\n}\n"
        self.assertEqual(strip_cfg_test_and_comments(code), code)

    def test_raw_strings_with_hashes_are_kept(self):
        code = (
            'const A: &str = r##"quoted " and // inside"##;\n'
            'const B: &str = r#"x"#;\n'
            '// removed comment after strings\n'
            'const C: u8 = 1;\n'
        )
        self.assertEqual(
            strip_cfg_test_and_comments(code),
            'const A: &str = r##"quoted " and // inside"##;\n'
            'const B: &str = r#"x"#;\n'
            '\n'
            'const C: u8 = 1;\n',
        )

    def test_cfg_test_items_and_comments_are_removed(self):
        code = (
            "// line comment\n"
            "fn kept() { 1 /* block */ }\n"
            "#[cfg(test)]\n"
            "mod tests {\n"
            "    fn hidden() {}\n"
            "}\n"
            "fn after() { 2 }\n"
        )
        self.assertEqual(
            strip_cfg_test_and_comments(code),
            "\nfn kept() { 1   }\n\nfn after() { 2 }\n",
        )

    def test_strings_containing_cfg_test_are_kept(self):
        code = 'fn f() { let s = "#[cfg(test)]"; }\n'
        self.assertEqual(strip_cfg_test_and_comments(code), code)


if __name__ == "__main__":
    unittest.main()
