"""Regression tests for the Phase 1 *_ops.rs audit."""

from contextlib import redirect_stderr, redirect_stdout
from io import StringIO
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest

from scripts.audit_ops_modules import (
    CATEGORIES,
    ROOT,
    audit,
    check_ledger,
    main,
    split_tests,
    strip_literals,
)

LEDGER = "docs/audit/ops-modules-classification-2026-12-25.md"


class RustParsingTests(unittest.TestCase):
    def test_inline_items_and_literals(self):
        source = r'''
            // #[cfg(test)] mod fake { x_ops::bad() }
            fn live<'a>(x: &'a str) { first_ops::f(); }
            #[cfg(test)] mod one {
                fn a() { let brace = '}'; a_ops::f(); }
                /* } /* nested */ #[cfg(test)] */
                const RAW: &str = br##"} " # // fake_ops"##;
            }
            fn live_again() { second_ops::f(); }
            #[cfg( all(feature = "foo", test) )] #[allow(dead_code)]
            pub fn b() { if true { b_ops::f("}"); } }
            #[cfg(not(test))] fn normal() { third_ops::f(); }
            #[cfg(any(feature="test", test))] fn optional() { fourth_ops::f(); }
            #[cfg(test)] use crate::{a_ops, b_ops};
            mod scoped_inner {
                #![cfg(test)]
                fn inner_only() { inner_ops::f(); }
            }
            #[test] fn standalone() { last_ops::f(); }
            fn after() { after_ops::f(); }
        '''
        prod, unit = split_tests(strip_literals(source)[0])
        for name in ("first_ops", "second_ops", "third_ops", "fourth_ops", "after_ops"):
            self.assertIn(name, prod)
            self.assertNotIn(name, unit)
        for name in ("a_ops", "b_ops", "inner_ops", "last_ops"):
            self.assertIn(name, unit)
            self.assertNotIn(name, prod)
        self.assertNotIn("fake_ops", prod + unit)

    def test_file_types_and_public_api(self):
        with TemporaryDirectory() as folder:
            root = Path(folder)
            files = {
                "src/x_ops.rs": '''//! A001 and A001
                    /* B002 */ pub fn f() { x_ops::f(); }
                    pub struct X; pub enum E {} pub trait T {} pub type U = u8;
                    pub const S: &str = "C003";
                    pub(crate) fn internal() {}
                    #[cfg(test)] pub fn local_test() { x_ops::f(); }
                ''',
                "src/y_ops.rs": "pub fn y() {}",
                "src/lib.rs": '''
                    pub mod x_ops;
                    pub mod y_ops;
                    pub use crate::{
                        x_ops::X as PublicX, y_ops::*
                    };
                    #[cfg(test)] mod scenarios;
                    #[cfg(test)] #[path = "more.rs"] mod extra;
                    #[path = "reversed.rs"] #[cfg(test)] mod check;
                    #[cfg(test)] mod inline {
                        mod nested;
                        include!("included.rs");
                    }
                    fn production() { y_ops::y(); }
                ''',
                "src/scenarios.rs": "mod inner; use crate::x_ops;",
                "src/scenarios/inner.rs": "use crate::x_ops::*;",
                "src/more.rs": "use crate::x_ops;",
                "src/reversed.rs": "use crate::x_ops;",
                "src/inline/nested.rs": "use crate::x_ops;",
                "src/included.rs": "use crate::x_ops;",
                "src/child/mod.rs": '''
                    pub use crate::x_ops::f;
                    #[cfg(test)] mod tests { use crate::x_ops; }
                    fn live() { crate::y_ops::y(); }
                ''',
                "src/bin/demo.rs": "use example::y_ops;",
                "tests/sub/check.rs": "use example::x_ops;",
                "tests/doc.rs": '// x_ops\nconst S: &str = "y_ops";',
                "benches/profile.rs": "use example::x_ops;",
                "examples/demo.rs": "use example::x_ops;",
            }
            for name, source in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(source, encoding="utf-8")
            x, y = audit(root)
            self.assertEqual(x["lines"], len(files["src/x_ops.rs"].splitlines()))
            self.assertEqual(x["card_ids"], ["A001", "B002"])
            self.assertEqual(x["public_items"], 6)
            self.assertEqual(x["pub_mod"], ["src/lib.rs"])
            self.assertEqual(x["pub_use"], ["src/child/mod.rs", "src/lib.rs"])
            self.assertEqual(y["pub_use"], ["src/lib.rs"])
            self.assertEqual(x["prod_refs"], [])
            self.assertEqual(x["unit_refs"], [
                "src/child/mod.rs", "src/included.rs", "src/inline/nested.rs", "src/more.rs",
                "src/reversed.rs", "src/scenarios.rs", "src/scenarios/inner.rs",
            ])
            self.assertEqual(x["integration_refs"], ["tests/sub/check.rs"])
            self.assertEqual(x["bench_refs"], ["benches/profile.rs"])
            self.assertEqual(x["example_refs"], ["examples/demo.rs"])
            self.assertEqual(y["prod_refs"], ["src/bin/demo.rs", "src/child/mod.rs", "src/lib.rs"])
            self.assertEqual(y["integration_refs"], [])
            self.assertEqual(y["example_refs"], [])


class LedgerTests(unittest.TestCase):
    def test_missing_stale_duplicate_and_unsafe_classifications(self):
        rows = [dict(module=name, prod_refs=["src/main.rs"], unit_refs=[], integration_refs=[])
                for name in ("first_ops", "second_ops", "missing_ops")]
        with TemporaryDirectory() as folder:
            path = Path(folder) / "ledger.md"
            path.write_text("""| module | category | lines | prod_refs | test_refs | pub_use | related_cards_or_issues | rationale |
| --- | --- | --- | --- | --- | --- | --- | --- |
| first_ops | removable | 1 | 0 | 0 | 0 | - | first |
| second_ops | test_only | 1 | 0 | 1 | 0 | - | second |
| second_ops | typo | 1 | 0 | 1 | 0 | - | repeated |
| old_ops | removable | 1 | 0 | 0 | 0 | - | stale |
""", encoding="utf-8")
            errors, _ = check_ledger(path, rows)
        for message in ("missing_ops: missing", "old_ops: stale", "duplicate row",
                        "invalid category", "removable has production", "test_only has production"):
            self.assertIn(message, "\n".join(errors))

    def test_committed_ledger_structure(self):
        """Validate the dated snapshot ledger syntax without coupling unrelated PRs to live src/."""
        ledger_path = ROOT / LEDGER
        self.assertTrue(ledger_path.is_file(), f"missing ledger: {LEDGER}")
        seen = set()
        in_table = False
        for line in ledger_path.read_text(encoding="utf-8").splitlines():
            if not line.lstrip().startswith("|"):
                in_table = False
                continue
            cells = [s.strip().strip("`") for s in line.strip().strip("|").split("|")]
            if cells[:2] == ["module", "category"]:
                in_table = True
                continue
            if not in_table or all(c in ":-" for c in cells[0]):
                continue
            self.assertEqual(len(cells), 8, f"expected 8 columns: {line}")
            name = cells[0].removeprefix("src/").removesuffix(".rs")
            self.assertNotIn(name, seen, f"duplicate row for {name}")
            seen.add(name)
            self.assertIn(cells[1], CATEGORIES, f"invalid category for {name}: {cells[1]}")
        self.assertGreaterEqual(len(seen), 98)

    def test_cli_check_ledger_on_synthetic_repo(self):
        """Verify --check-ledger CLI exit codes on an isolated fixture tree."""
        with TemporaryDirectory() as folder:
            root = Path(folder)
            (root / "src").mkdir()
            (root / "src/a_ops.rs").write_text("pub fn a() {}\n", encoding="utf-8")
            (root / "src/lib.rs").write_text(
                "pub mod a_ops;\nfn live() { a_ops::a(); }\n", encoding="utf-8"
            )
            ledger = root / "ledger.md"
            ledger.write_text(
                "| module | category | lines | prod_refs | test_refs | pub_use | related_cards_or_issues | rationale |\n"
                "| --- | --- | --- | --- | --- | --- | --- | --- |\n"
                "| a_ops | production_wired | 1 | 1 | 0 | 0 | - | wired |\n",
                encoding="utf-8",
            )
            errors, counts = check_ledger(ledger, audit(root))
            self.assertEqual(errors, [])
            self.assertEqual(counts["production_wired"], 1)

        out, err = StringIO(), StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            code = main(["--summary"])
        self.assertEqual(code, 0, err.getvalue())
        self.assertIn("modules=", out.getvalue())
        self.assertIn("example_refs=", out.getvalue())


if __name__ == "__main__":
    unittest.main()
