import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts import ai_tasks as tasks


class TaskTests(unittest.TestCase):
    def draft(self, *extra):
        out = io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(io.StringIO()):
            tasks.main(["issue", "--title", "支払い", "--context", "docs/design.md",
                        "--tier", "3", "--accept", "割引は一度", "--allow", r".\src\engine\a.rs",
                        "--deny", "UI", "--check", "cargo test --locked --lib costs", *extra])
        return json.loads(out.getvalue())

    def test_issue_is_a_draft_with_serial_label(self):
        draft = self.draft("--cards", "A001", "C123")
        self.assertEqual(draft["labels"], ["atelier:tier-3", "atelier:serial"])
        for text in ["完了条件", "触る範囲", "検証コマンド", "A001, C123", "割引は一度"]:
            self.assertIn(text, draft["body"])

    def test_reject_single_card_and_empty_criteria(self):
        for args in [("--cards", "A001", "a001"), ("--accept", " ")]:
            with self.assertRaises(SystemExit):
                self.draft(*args)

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

    def listing(self, *args):
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            tasks.main(["queue", *args])
        return json.loads(out.getvalue())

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
            Path(root, "old name.txt").write_text("content", encoding="utf-8")
            git("add", ".")
            git("commit", "-qm", "base")
            base = git("rev-parse", "HEAD")
            git("mv", "old name.txt", "new name.txt")
            git("commit", "-qm", "rename")
            head = git("rev-parse", "HEAD")
            for setting in ("true", "false"):
                with self.subTest(renames=setting):
                    git("config", "diff.renames", setting)
                    self.assertCountEqual(tasks.inspect(base, head, root)["files"],
                                          ["old name.txt", "new name.txt"])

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
