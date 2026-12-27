import tempfile
import unittest
from pathlib import Path

import scripts.check_web_decision_types as check


class WebDecisionTypesTest(unittest.TestCase):
    def make_tree(self, web_rs, index_html, paid_plow_rs=""):
        temp = tempfile.TemporaryDirectory()
        root = Path(temp.name)
        (root / "src/web").mkdir(parents=True)
        (root / "web").mkdir()
        (root / "src/web.rs").write_text(web_rs, encoding="utf-8")
        (root / "web/index.html").write_text(index_html, encoding="utf-8")
        if paid_plow_rs:
            (root / "src/web/paid_plow.rs").write_text(paid_plow_rs, encoding="utf-8")
        self.addCleanup(temp.cleanup)
        return root

    def test_current_repository_has_no_unhandled_types(self):
        root = Path(__file__).resolve().parents[1]
        self.assertEqual(check.check(root), [])

    def test_unhandled_emitted_type_is_reported(self):
        root = self.make_tree(
            'json!({"type": "new_view", "decision_id": 1})',
            'else if(decision.type==="other_view"){}',
        )
        missing = check.check(root)
        self.assertEqual([name for name, _ in missing], ["new_view"])

    def test_client_optional_chain_and_inequality_are_handled(self):
        root = self.make_tree(
            'json!({"type": "new_view"})',
            'if(decision?.type!=="new_view")return;',
        )
        self.assertEqual(check.check(root), [])

    def test_unsupported_fallback_is_ignored(self):
        root = self.make_tree('json!({"type": "unsupported"})', "")
        self.assertEqual(check.check(root), [])

    def test_allowlisted_type_is_ignored(self):
        root = self.make_tree('json!({"type": "spend_resource"})', "")
        self.assertEqual(check.check(root), [])

    def test_dynamic_paid_plow_types_are_extracted(self):
        root = self.make_tree(
            "",
            "",
            'let (kind, card, cost) = match self.source {\n'
            '    OwnerPlowSource::SeedAlmanac => ("paid_plow", "E018", 1),\n'
            '    OwnerPlowSource::MolePlow => ("additional_plow", "C020", 0),\n'
            '};',
        )
        missing = [name for name, _ in check.check(root)]
        self.assertEqual(missing, ["additional_plow", "paid_plow"])


if __name__ == "__main__":
    unittest.main()
