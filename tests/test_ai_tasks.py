import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts import ai_tasks as tasks


class TaskTests(unittest.TestCase):
    def test_queue_ignores_commented_links(self):
        rows = [
            dict(number=1, state="open", title="original", body="Closes #42"),
            dict(number=2, state="open", title="other", body=(
                "<!-- Fixes #42 --> Resolves #43\r\n"
                "<!--\r\nSupersedes #1\r\nCloses #44\r\n-->\r\n"
                "Supersedes #3"
            )),
            dict(number=3, state="open", title="old", body=None),
        ]
        original, other, old = tasks.queue(rows)
        self.assertEqual(original["next"], "inspect")
        self.assertEqual(other["issues"], [43])
        self.assertEqual(old["replaced_by"], [2])

    def draft(self, *extra, allow=r".\src\engine\a.rs"):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            tasks.main(["issue", "--title", "支払い", "--context", "docs/design.md",
                        "--tier", "3", "--accept", "割引は一度", "--allow", allow,
                        "--deny", "UI", "--check", "cargo test --locked --lib costs", *extra])
        return json.loads(out.getvalue())

    def test_serial_label_normalizes_only_for_matching(self):
        for path in ("src/./model.rs", r".\.\src\\registry.rs", "src/cards/../model.rs"):
            with self.subTest(path=path):
                draft = self.draft(allow=path)
                self.assertIn("atelier:serial", draft["labels"])
                self.assertIn(path, draft["body"])
        self.assertNotIn("atelier:serial", self.draft(allow="src/engine/../web.rs")["labels"])

    def test_issue_is_a_draft_with_serial_label(self):
        draft = self.draft("--cards", "A001", "C123")
        self.assertEqual(draft["labels"], ["atelier:tier-3", "atelier:serial"])
        for text in ["完了条件", "触る範囲", "検証コマンド", "A001, C123", "割引は一度"]:
            self.assertIn(text, draft["body"])

    def test_single_card_issue(self):
        self.assertIn("対象カード A001", self.draft("--cards", "a001")["body"])

    def test_reject_invalid_cards_and_empty_criteria(self):
        for args in [("--cards", "A001", "a001"), ("--cards", "A001", "B002", "a001"),
                     ("--cards", "A01"), ("--cards", "A００１"), ("--accept", " ")]:
            with self.subTest(args=args), self.assertRaises(SystemExit):
                self.draft(*args)

    def test_queue_ignores_fenced_examples(self):
        old = dict(number=1, state="open", title="old", body="Fixes #42")
        example = dict(old, number=2, body=(
            "Closes #11\r\n  ````md\r\n```\nCloses #42\n~~~\nSupersedes #1\n"
            "  `````  \nResolves #12\nFixes\n~~~text\nFixes #42\n~~~\n#99"))
        first, second = tasks.queue([old, example])
        self.assertEqual(second["issues"], [11, 12])
        self.assertEqual(first["replaced_by"], [])
        self.assertEqual(first["next"], "inspect")
        self.assertEqual(second["same_issue"], [])

    def test_queue_unclosed_fence_ends_at_pr_boundary(self):
        old = dict(number=1, state="open", title="old", body="~~~\nFixes #42")
        new = dict(old, number=2, body="Supersedes #1\nFixes #42")
        first, second = tasks.queue([old, new])
        self.assertEqual(first["issues"], [])
        self.assertEqual(first["replaced_by"], [2])
        self.assertEqual(second["issues"], [42])


    def test_queue_colon_keywords_match_plain_references(self):
        first = dict(number=1, state="open", title="first", body="Closes #42")
        second = dict(first, number=2, body="CLOSES: #42\nFixes: #43\nResolved: #44\nFixes:: #45")
        with patch.object(tasks, "gh", return_value=[[first, second]]):
            rows = self.listing("--issue", "42")
        self.assertEqual([row["pr"] for row in rows], [1, 2])
        self.assertEqual(rows[1]["issues"], [42, 43, 44])
        self.assertEqual(rows[0]["same_issue"], [2])
        self.assertEqual(rows[1]["next"], "check_overlap")

    def test_queue_across_pages(self):
        old = dict(number=1, state="open", title="old", body="Fixes #42", draft=False)
        new = dict(old, number=2, body="Supersedes #1\nCloses #42", draft=True)
        with patch.object(tasks, "gh", return_value=[[old], [new, dict(old, number=3, state="closed")]]):
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                tasks.main(["queue"])
        first, second = json.loads(out.getvalue())
        self.assertEqual(first["same_issue"], [2])
        self.assertEqual(first["replaced_by"], [2])
        self.assertEqual(second["next"], "check_overlap")

    def test_duplicate_pr_across_pages_fails_before_filtering(self):
        old = dict(number=1, state="open", title="old", body="Fixes #42")
        changed = dict(old, body="Closes #43")
        with patch.object(tasks, "gh", return_value=[[old], [changed, dict(old, number=2)]]):
            err = io.StringIO()
            with contextlib.redirect_stderr(err), self.assertRaises(SystemExit) as error:
                self.listing("--pr", "2", "--summary")
            self.assertEqual(error.exception.code, 2)
            self.assertIn("duplicate open PR #1", err.getvalue())

    def test_duplicate_pr_with_legacy_number_is_rejected(self):
        row = dict(state="open", title="same")
        with self.assertRaisesRegex(ValueError, "duplicate open PR #7"):
            tasks.queue([dict(row, number=7), dict(row, issue_number="7")])

    def listing(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            tasks.main(["queue", *args])
        return json.loads(out.getvalue())

    def test_card_filter_across_issues(self):
        row = dict(number=1, state="open", title="E126", body="Card: A001、e126職業\r\nCloses #42")
        rows = [row, dict(row, number=2, body="card: E126\nCloses #43"),
                dict(row, number=3, body="Card: E1260 XE126\nE126\nCloses #42"),
                dict(row, number=4, body="Card: <対象カードID（例: E126）>"),
                dict(row, number=5, state="closed")]
        with patch.object(tasks, "gh", return_value=[rows[:1], rows[1:]]):
            result = self.listing("--card", "e126")
            self.assertEqual([t["pr"] for t in result], [1, 2])
            self.assertEqual(result[0]["same_issue"], [3])
            summary = self.listing("--card", "B002", "A001", "--issue", "42", "--summary")
            self.assertEqual((summary["open_prs"], summary["matched"]), (4, 1))
            with self.assertRaises(SystemExit), contextlib.redirect_stderr(io.StringIO()):
                self.listing("--card", "A01")

    def test_filtered_queue_preserves_links_to_excluded_pages(self):
        old = dict(number=1, state="open", title="old", body="Fixes #42", draft=False)
        new = dict(old, number=2, body="Supersedes #1\nCloses #42")
        with patch.object(tasks, "gh", return_value=[[old], [new]]):
            result = self.listing("--pr", "1", "--next", "check_overlap")
        self.assertEqual([t["pr"] for t in result], [1])
        self.assertEqual(result[0]["same_issue"], [2])
        self.assertEqual(result[0]["replaced_by"], [2])

    def test_offline_summary_counts_selected_open_prs(self):
        row = dict(issue_number=1, state="OPEN", title="a", body="Fixes #42", draft=False)
        rows = [row, dict(row, issue_number=2, body="Closes #43", draft=True),
                dict(row, issue_number=3, state="closed")]
        with tempfile.TemporaryDirectory() as folder, patch.object(tasks, "gh") as gh:
            path = Path(folder) / "prs.json"
            path.write_text(json.dumps(rows), encoding="utf-8-sig")
            source = ("--input", str(path))
            summary = self.listing(*source, "--issue", "43", "44", "--summary")
            self.assertEqual(summary, dict(open_prs=2, matched=1,
                             by_next=dict(check_overlap=0, inspect=0, wait_draft=1)))
            self.assertEqual(self.listing(*source, "--issue", "43", "--pr", "1"), [])
            self.assertEqual(self.listing(*source), tasks.queue(rows))
            gh.assert_not_called()

    def test_check_count_must_match_on_every_page(self):
        pages = [dict(total_count=2, check_runs=[
            dict(id=i, name=str(i), conclusion="success", head_sha="x", html_url="url")
        ]) for i in range(2)]
        self.assertEqual(len(tasks.checks(pages, "x")), 2)
        for count in (1, 3):
            with self.subTest(count=count), self.assertRaisesRegex(ValueError, "incomplete"):
                pages[1]["total_count"] = count
                tasks.checks(pages, "x")

    def test_check_results_remain_distinct(self):
        runs = [dict(id=i, name=str(i), conclusion=result, status="queued", head_sha="x", html_url="url")
                for i, result in enumerate(["success", "skipped", "neutral", "failure", None])]
        pages = [dict(total_count=5, check_runs=runs)]
        self.assertEqual([c["result"] for c in tasks.checks(pages, "x")],
                         ["success", "skipped", "neutral", "failure", "queued"])
        with self.assertRaises(ValueError):
            tasks.checks(pages, "old")
        with self.assertRaises(ValueError):
            tasks.checks(pages * 2, "x")

    @patch.object(tasks, "inspect", return_value={"conflicts": []})
    @patch.object(tasks.subprocess, "run")
    @patch.object(tasks, "gh")
    @patch.object(tasks, "git", return_value="fresh\trefs/heads/main\na\trefs/pull/7/head\n")
    def test_live_snapshot_rejects_changed_pr(self, git, gh, run, inspect):
        pr = dict(state="open", head=dict(sha="a", ref="feature"), base=dict(sha="b", ref="main"),
                  draft=False, assignees=[])
        pages = [dict(total_count=0, check_runs=[])]
        gh.side_effect = [pr, pages, pr, pr, pages, dict(pr, head=dict(sha="c"))]
        args = tasks.argparse.Namespace(pr=7, commits=None)
        self.assertEqual(tasks.review(args)["checks"], [])
        inspect.assert_called_once_with("fresh", "a")
        self.assertIn("--no-write-fetch-head", run.call_args.args[0])
        with self.assertRaises(ValueError):
            tasks.review(args)
        gh.side_effect = [pr, pages, pr]
        git.side_effect = [git.return_value, git.return_value.replace("fresh", "new")]
        with self.assertRaisesRegex(ValueError, "changed"):
            tasks.review(args)

    def test_review_lists_both_paths_of_a_rename(self):
        with tempfile.TemporaryDirectory() as root:
            def git(*args):
                return tasks.git("-c", "user.name=test", "-c", "user.email=test@example.org",
                                 "-c", "commit.gpgsign=false", *args, cwd=root).strip()

            git("init", "-q")
            Path(root, "old name").write_text("content", encoding="utf-8")
            git("add", ".")
            git("commit", "-qm", "base")
            base = git("rev-parse", "HEAD")
            git("mv", "old name", "new name")
            git("commit", "-qm", "rename")
            head = git("rev-parse", "HEAD")
            for setting in ("true", "false"):
                with self.subTest(renames=setting):
                    git("config", "diff.renames", setting)
                    report = tasks.inspect(base, head, root)
                    self.assertCountEqual(report["files"], ["old name", "new name"])

    def test_local_merge_preserves_worktree(self):
        with tempfile.TemporaryDirectory() as root:
            def git(*args):
                return tasks.git("-c", "user.name=test", "-c", "user.email=test@example.org",
                                 "-c", "commit.gpgsign=false", *args, cwd=root).strip()

            def commit(value):
                path.write_text(value, encoding="utf-8")
                git("add", ".")
                git("commit", "-qm", value)
                return git("rev-parse", "HEAD")

            git("init", "-q")
            path = Path(root, "a b.txt")
            base = commit("base")
            left = commit("left")
            git("switch", "-q", "--detach", base)
            right = commit("right")
            path.write_text("uncommitted")
            self.assertEqual(tasks.inspect(left, right, root)["conflicts"], ["a b.txt"])
            self.assertEqual(tasks.inspect(base, right, root)["next"], "independent_review")
            self.assertEqual(tasks.inspect(right, base, root)["next"], "verify_already_integrated")
            self.assertEqual(path.read_text(), "uncommitted")
            self.assertEqual(git("rev-parse", "HEAD"), right)
            with self.assertRaises(ValueError):
                tasks.inspect("--help", right, root)
