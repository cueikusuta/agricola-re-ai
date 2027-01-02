"""Card scope extraction from PR metadata for ledger drift reporting."""
import contextlib
import importlib.util
import io
import json
from pathlib import Path
import subprocess
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
SPEC = importlib.util.spec_from_file_location("ledger_pr_scope", ROOT / "scripts" / "ledger_pr_scope.py")
module = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(module)


class LedgerPrScopeTests(unittest.TestCase):
    def test_body_card_lines_union_case_and_ignore_placeholder(self):
        body = "Card: a001, B002\nCard: <E126>\nnot a card: C003\nCard: B002\n"
        self.assertEqual(module.cards_from_body(body), {"A001", "B002"})

    def test_changed_files_extract_ids_from_paths(self):
        changed = [
            "src/cards/per_card/a046.rs",
            "data/bga-card-specs/b138.json",
            "tests/a142_a147_a160_condition_parity.rs",
            "src/cards/band_a.rs",
            "docs/design.md",
            "",
        ]
        self.assertEqual(module.cards_from_changed_files(changed), {"A046", "B138", "A142", "A147", "A160"})

    def test_extract_cards_sorts_and_deduplicates(self):
        body = "Card: A001, B002\n"
        changed = ["data/bga-card-specs/a001.json", "tests/test_ledger_sync_ci_gate.py"]
        self.assertEqual(module.extract_cards(body, changed), ["A001", "B002"])

    def test_cli_prints_comma_separated_scope(self):
        with tempfile.TemporaryDirectory() as temp_dir:
            base = Path(temp_dir)
            body = base / "body.md"
            files = base / "files.txt"
            body.write_text("Card: A001\n", encoding="utf-8")
            files.write_text("src/cards/per_card/b002.rs\n", encoding="utf-8")
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                self.assertEqual(module.main(["--body-file", str(body), "--changed-files-file", str(files)]), 0)
            self.assertEqual(out.getvalue().strip(), "A001,B002")

    def test_shared_paths_mark_unknown_scope(self):
        scope = module.classify_scope(
            "",
            ["src/model/pending_resume.rs", "src/web.rs", "src/web/tests.rs", "web/index.html"],
        )
        self.assertEqual(scope["kind"], "shared")
        self.assertEqual(scope["cards"], [])
        self.assertIn("src/model/pending_resume.rs", scope["shared_paths"])

    def test_unrelated_paths_are_out_of_scope(self):
        scope = module.classify_scope("", [".github/workflows/card-audits.yml", "docs/design.md"])
        self.assertEqual(
            scope,
            {"kind": "none", "cards": [], "shared_paths": [], "ledger_ids": []},
        )

    def test_cards_and_shared_are_independent_and_ledger_paths_are_scoped(self):
        scope = module.classify_scope(
            "Card: A144\n",
            [
                "src/cards/per_card/a144.rs",
                "data/bga-card-base-ledger.csv",
                "data/bga-card-specs/A144.json",
                "src/engine.rs",
            ],
            ledger_ids=["A144"],
        )
        self.assertEqual(scope["kind"], "shared")
        self.assertEqual(scope["cards"], ["A144"])
        self.assertEqual(scope["shared_paths"], ["src/engine.rs"])
        self.assertEqual(scope["ledger_ids"], ["A144"])

    def test_ledger_changed_rows_outside_card_scope_fail_closed(self):
        scope = module.classify_scope(
            "Card: A144\n",
            ["data/bga-card-base-ledger.csv", "src/cards/per_card/a144.rs"],
            ledger_ids=["A081"],
        )
        self.assertEqual(scope["kind"], "error")
        self.assertIn("A081", scope["error"])

    def test_ledger_patch_extracts_only_changed_row_card_ids(self):
        patch = "@@ -1,2 +1,2 @@\n-A081,old\n+A081,new\n A144,keep\n+B002,added\n"
        self.assertEqual(module.ledger_ids_from_patch(patch), ["A081", "B002"])

    def test_github_scope_checks_head_base_file_count_and_uses_event_body(self):
        head = "a" * 40
        base_sha = "c" * 40
        meta = {
            "head": {"sha": head},
            "base": {"sha": base_sha, "ref": "main"},
            "changed_files": 1,
            "body": "Card: Z999\n",
        }

        def gh_side_effect(command, *args, **kwargs):
            if "pulls/7/files" in " ".join(command):
                return json.dumps([[{"filename": "src/cards/per_card/b002.rs"}]])
            return json.dumps(meta)

        with tempfile.TemporaryDirectory() as temp_dir, mock.patch.object(
            subprocess, "check_output", side_effect=gh_side_effect
        ):
            base = Path(temp_dir)
            body = base / "body.md"
            body.write_text("Card: A001\n", encoding="utf-8")
            output = base / "output.txt"
            summary = base / "summary.md"
            self.assertEqual(
                module.resolve_github_pr_scope(
                    "o/r", 7, head, base_sha, "main", body, output, summary
                ),
                0,
            )
            self.assertIn("scope_kind=cards", output.read_text(encoding="utf-8"))
            self.assertIn("cards=A001,B002", output.read_text(encoding="utf-8"))
            self.assertIn("ledger scope kind: cards", summary.read_text(encoding="utf-8"))

    def test_github_scope_fails_closed_when_ledger_patch_is_missing(self):
        head = "a" * 40
        base_sha = "c" * 40
        meta = {
            "head": {"sha": head},
            "base": {"sha": base_sha, "ref": "main"},
            "changed_files": 1,
            "body": "Card: A001\n",
        }

        def gh_side_effect(command, *args, **kwargs):
            if "pulls/9/files" in " ".join(command):
                return json.dumps([[{"filename": "data/bga-card-base-ledger.csv"}]])
            return json.dumps(meta)

        with tempfile.TemporaryDirectory() as temp_dir, mock.patch.object(
            subprocess, "check_output", side_effect=gh_side_effect
        ):
            base = Path(temp_dir)
            body = base / "body.md"
            body.write_text("Card: A001\n", encoding="utf-8")
            output = base / "output.txt"
            summary = base / "summary.md"
            scope_json = base / "scope.json"
            self.assertEqual(
                module.resolve_github_pr_scope(
                    "o/r", 9, head, base_sha, "main", body, output, summary, scope_json
                ),
                0,
            )
            self.assertIn("scope_kind=error", output.read_text(encoding="utf-8"))
            self.assertIn("without a full diff patch", summary.read_text(encoding="utf-8"))
            self.assertEqual(json.loads(scope_json.read_text(encoding="utf-8"))["kind"], "error")

    def test_github_scope_accepts_lagging_pr_base_sha_when_allowed(self):
        head = "a" * 40
        stale_pr_base = "c" * 40
        live_base = "e" * 40
        meta = {
            "head": {"sha": head},
            "base": {"sha": stale_pr_base, "ref": "main"},
            "changed_files": 1,
            "body": "",
        }

        def gh_side_effect(command, *args, **kwargs):
            if "pulls/10/files" in " ".join(command):
                return json.dumps([[{"filename": "src/cards/per_card/b002.rs"}]])
            return json.dumps(meta)

        with tempfile.TemporaryDirectory() as temp_dir, mock.patch.object(
            subprocess, "check_output", side_effect=gh_side_effect
        ):
            base = Path(temp_dir)
            body = base / "body.md"
            body.write_text("", encoding="utf-8")
            output = base / "output.txt"
            summary = base / "summary.md"
            scope_json = base / "scope.json"
            self.assertEqual(
                module.resolve_github_pr_scope(
                    "o/r",
                    10,
                    head,
                    live_base,
                    "main",
                    body,
                    output,
                    summary,
                    scope_json,
                    allow_stale_pr_base=True,
                ),
                0,
            )
            self.assertIn("scope_kind=cards", output.read_text(encoding="utf-8"))
            scope = json.loads(scope_json.read_text(encoding="utf-8"))
            self.assertEqual(scope["kind"], "cards")
            self.assertEqual(scope["cards"], ["B002"])
            self.assertEqual(scope["base_sha"], live_base)
            self.assertEqual(scope["base_advanced_from"], stale_pr_base)

    def test_github_scope_still_rejects_base_ref_retarget_when_stale_allowed(self):
        head = "a" * 40
        live_base = "e" * 40
        meta = {
            "head": {"sha": head},
            "base": {"sha": "c" * 40, "ref": "dev"},
            "changed_files": 1,
            "body": "",
        }
        with tempfile.TemporaryDirectory() as temp_dir, mock.patch.object(
            subprocess, "check_output", return_value=json.dumps(meta)
        ):
            base = Path(temp_dir)
            body = base / "body.md"
            body.write_text("", encoding="utf-8")
            output = base / "output.txt"
            summary = base / "summary.md"
            self.assertEqual(
                module.resolve_github_pr_scope(
                    "o/r",
                    11,
                    head,
                    live_base,
                    "main",
                    body,
                    output,
                    summary,
                    allow_stale_pr_base=True,
                ),
                0,
            )
            self.assertIn("scope_kind=error", output.read_text(encoding="utf-8"))
            self.assertIn("PR base mismatch", summary.read_text(encoding="utf-8"))

    def test_ledger_relevant_paths_cover_card_and_ledger_inputs(self):
        changed = [
            "src/cards/per_card/a144.rs",
            "data/bga-card-base-ledger.csv",
            "data/bga-card-specs/A144.json",
            "src/registry.rs",
            "src/registry/builder.rs",
            "tests/card_scenarios/band_a.rs",
            "scripts/sync_card_ledger.py",
            "docs/design.md",
            "src/engine.rs",
            "scripts/ci_metrics.py",
            "",
        ]
        self.assertEqual(
            module.ledger_relevant_paths(changed),
            [
                "data/bga-card-base-ledger.csv",
                "data/bga-card-specs/A144.json",
                "scripts/sync_card_ledger.py",
                "src/cards/per_card/a144.rs",
                "src/registry.rs",
                "src/registry/builder.rs",
                "tests/card_scenarios/band_a.rs",
            ],
        )
        self.assertEqual(module.ledger_relevant_paths(["docs/design.md", "src/engine.rs"]), [])

    def test_github_scope_reports_ledger_relevance_in_outputs(self):
        head = "a" * 40
        base_sha = "c" * 40
        meta = {
            "head": {"sha": head},
            "base": {"sha": base_sha, "ref": "main"},
            "changed_files": 1,
            "body": "",
        }
        for filename, expected in [
            ("src/cards/per_card/b002.rs", "ledger_relevant=true"),
            ("docs/design.md", "ledger_relevant=false"),
        ]:
            with self.subTest(filename=filename), tempfile.TemporaryDirectory() as temp_dir, \
                    mock.patch.object(subprocess, "check_output", side_effect=lambda command, *a, **k: (
                        json.dumps([[{"filename": filename}]])
                        if "pulls/12/files" in " ".join(command)
                        else json.dumps(meta)
                    )):
                base = Path(temp_dir)
                body = base / "body.md"
                body.write_text("", encoding="utf-8")
                output = base / "output.txt"
                self.assertEqual(
                    module.resolve_github_pr_scope(
                        "o/r", 12, head, base_sha, "main", body, output, None
                    ),
                    0,
                )
                self.assertIn(expected, output.read_text(encoding="utf-8"))

    def test_github_scope_resolves_missing_ledger_patch_from_snapshots(self) -> None:
        head = "a" * 40
        base_sha = "c" * 40
        meta = {
            "head": {"sha": head},
            "base": {"sha": base_sha, "ref": "main"},
            "changed_files": 1,
            "body": "Card: A001\n",
        }

        def gh_side_effect(command, *args, **kwargs):
            joined = " ".join(command)
            if "pulls/10/files" in joined:
                return json.dumps([[{"filename": "data/bga-card-base-ledger.csv"}]])
            if "contents/data/bga-card-base-ledger.csv?ref=" + base_sha in joined:
                return "card_id,implementation_status\nA001,not_started\nA002,not_started\n"
            if "contents/data/bga-card-base-ledger.csv?ref=" + head in joined:
                return "card_id,implementation_status\nA001,tested\nA002,not_started\n"
            return json.dumps(meta)

        with tempfile.TemporaryDirectory() as temp_dir, mock.patch.object(
            subprocess, "check_output", side_effect=gh_side_effect
        ):
            base = Path(temp_dir)
            body = base / "body.md"
            body.write_text("Card: A001\n", encoding="utf-8")
            output = base / "output.txt"
            summary = base / "summary.md"
            scope_json = base / "scope.json"
            self.assertEqual(
                module.resolve_github_pr_scope(
                    "o/r", 10, head, base_sha, "main", body, output, summary, scope_json
                ),
                0,
            )
            self.assertIn("scope_kind=cards", output.read_text(encoding="utf-8"))
            self.assertEqual(
                json.loads(scope_json.read_text(encoding="utf-8"))["ledger_ids"],
                ["A001"],
            )

    def test_github_scope_rejects_identity_and_incomplete_file_mismatches(self):
        head = "a" * 40
        base_sha = "c" * 40
        good_meta = {
            "head": {"sha": head},
            "base": {"sha": base_sha, "ref": "main"},
            "changed_files": 2,
            "body": "",
        }
        files_ok = [[{"filename": "src/x.rs"}, {"filename": "src/y.rs"}]]
        cases = [
            (
                dict(good_meta, head={"sha": "b" * 40}),
                files_ok,
                "head mismatch",
                False,
            ),
            (
                dict(good_meta, base={"sha": "d" * 40, "ref": "main"}),
                files_ok,
                "base mismatch",
                False,
            ),
            (
                good_meta,
                [[{"filename": "src/x.rs"}]],
                "files API returned 1 of 2",
                True,
            ),
        ]
        for meta_after, files, expected_reason, should_use_after in cases:
            calls = {"count": 0}

            def gh_side_effect(command, *args, **kwargs):
                if "pulls/8/files" in " ".join(command):
                    return json.dumps(files)
                calls["count"] += 1
                return json.dumps(good_meta if calls["count"] == 1 else meta_after)

            if should_use_after is False:
                # Make the mismatch visible on the before metadata too.
                def gh_side_effect(command, *args, **kwargs):
                    if "pulls/8/files" in " ".join(command):
                        return json.dumps(files)
                    return json.dumps(meta_after)

            with self.subTest(expected_reason=expected_reason), tempfile.TemporaryDirectory() as temp_dir, \
                    mock.patch.object(subprocess, "check_output", side_effect=gh_side_effect):
                base = Path(temp_dir)
                body = base / "body.md"
                body.write_text("", encoding="utf-8")
                output = base / "output.txt"
                summary = base / "summary.md"
                self.assertEqual(
                    module.resolve_github_pr_scope(
                        "o/r", 8, head, base_sha, "main", body, output, summary
                    ),
                    0,
                )
                self.assertIn("scope_kind=error", output.read_text(encoding="utf-8"))
                self.assertIn(expected_reason, summary.read_text(encoding="utf-8"))


if __name__ == "__main__":
    unittest.main()
