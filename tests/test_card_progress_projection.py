import unittest
from scripts.card_progress_projection import project
import io
import csv

def fixture():
    stream = io.StringIO()
    w = csv.writer(stream)
    w.writerow(["card_id","name_ja","implementation_status"])
    ids = [f"{d}{n:03d}" for d in "ABCDE" for n in range(1,169)]
    for i,cid in enumerate(ids):
        w.writerow([cid,cid, ("in_progress" if cid=="A003" else "implemented" if cid=="A004" else "tested" if cid=="A005" else "not_started")])
    def pr(number, cid, label=None, verdict=None, stale=False, status="modified"):
        p={"number":number,"title":cid,"state":"open","head":{"sha":"b"*40},"base":{"sha":"a"*40},
           "draft":False,"labels":[{"name":label}] if label else [],"changed_files":1,
           "files":[{"filename":f"src/cards/per_card/{cid.lower()}.rs","status":status}],
           "reviews":[],"checks":[]}
        if verdict:
            p["reviews"].append({"id":1,"commit_id":"c"*40 if stale else "b"*40,"state":"COMMENTED","user":{"login":"reviewer"},
                "body":f"Agent: test | model: unverified\n## 独立レビュー判定\n- 対象HEAD: {'c'*40 if stale else 'b'*40}\n- 判定: {verdict}","submitted_at":"2026-12-29T00:00:00Z"})
        return p
    return {"main":"a"*40,"repo":"test/repo","observed_at":"fixture","ledger":stream.getvalue(),
            "prs":[pr(1,"A001",verdict="不合格"),pr(2,"A005",verdict="不合格"),pr(3,"A006","atelier:superseded"),
                pr(4,"A007",verdict="不合格",stale=True),pr(5,"A008",status="removed"),
                pr(6,"A009",verdict="合格"),pr(7,"A009",verdict="不合格")],
            "issues":[{"number":10,"state":"open","title":"A002 action","labels":[{"name":"claim:persistent"}]}]}
class ProjectionTests(unittest.TestCase):
    def setUp(self):
        self.snapshot=fixture()
    def rows(self):
        return {r["card_id"]:r for r in project(self.snapshot)["cards"]}
    def test_counts(self):
        r=project(self.snapshot)
        self.assertEqual(sum(r["counts"].values()),840)
        self.assertEqual(len(r["counts"]),6)
    def test_submitted_is_not_acceptance(self):
        r=self.rows()
        self.assertEqual(r["A001"]["status"],"PR提出済")
        self.assertTrue(r["A001"]["needs_fix"])
        self.assertEqual(r["A005"]["status"],"検証完了")
        self.assertTrue(r["A005"]["needs_fix"])
    def test_claim_and_main_partial(self):
        r=self.rows()
        self.assertEqual([r[c]["status"] for c in ["A002","A003","A004"]],["実装中","部分実装済","実装完了"])
    def test_superseded_deleted_stale(self):
        r=self.rows()
        self.assertEqual(r["A006"]["status"],"未着手")
        self.assertFalse(r["A007"]["needs_fix"])
        self.assertEqual(r["A008"]["status"],"未着手")
    def test_multiple_candidates(self):
        r=self.rows()
        self.assertFalse(r["A009"]["needs_fix"])
        self.assertEqual(r["A009"]["negative_review_prs"],[7])
        self.assertEqual(r["A009"]["positive_review_prs"],[6])
    def test_partial_files_denied(self):
        self.snapshot["prs"][0]["changed_files"]=2
        with self.assertRaises(ValueError): project(self.snapshot)
    def test_wrong_ledger_denied(self):
        self.snapshot["ledger"]=self.snapshot["ledger"].replace("not_started","unknown",1)
        with self.assertRaises(ValueError): project(self.snapshot)
    def test_failure_not_auto_review(self):
        self.snapshot["prs"][3]["checks"]=[{"name":"Rust","status":"completed","conclusion":"failure","head_sha":"b"*40}]
        r=self.rows()["A007"]
        self.assertFalse(r["needs_fix"])
        self.assertEqual(r["candidates"][0]["checks_failed"],["Rust"])
    def test_hold_visible_without_auto_fix(self):
        self.snapshot["prs"][0]["labels"]=[{"name":"atelier:hold"}]
        r=self.rows()["A001"]
        self.assertEqual(r["status"],"PR提出済")
        self.assertTrue(r["candidates"][0]["hold"])
        self.assertTrue(r["needs_fix"])
    def test_supporting_card_file_is_not_target(self):
        self.snapshot["prs"][0]["files"].append({"filename":"src/cards/per_card/a005.rs","status":"modified"})
        self.snapshot["prs"][0]["changed_files"]=2
        self.snapshot["prs"][1]["reviews"]=[]
        self.assertFalse(self.rows()["A005"]["needs_fix"])
    def test_latest_checks_per_app(self):
        self.snapshot["prs"][3]["checks"]=[
            {"id":1,"app":{"id":7},"name":"Rust","status":"completed","conclusion":"failure","head_sha":"b"*40},
            {"id":2,"app":{"id":7},"name":"Rust","status":"completed","conclusion":"success","head_sha":"b"*40}]
        self.assertEqual(self.rows()["A007"]["candidates"][0]["checks_failed"],[])
    def test_missing_review_inventory_denied(self):
        del self.snapshot["prs"][0]["reviews"]
        with self.assertRaises(ValueError): project(self.snapshot)
    def test_missing_check_inventory_denied(self):
        del self.snapshot["prs"][0]["checks"]
        with self.assertRaises(ValueError): project(self.snapshot)
    def test_missing_label_inventory_denied(self):
        del self.snapshot["prs"][0]["labels"]
        with self.assertRaises(ValueError): project(self.snapshot)
    def test_stale_body_target_does_not_assert_fix(self):
        review=self.snapshot["prs"][0]["reviews"][0]
        review["body"]=review["body"].replace("b"*40,"c"*40)
        self.assertFalse(self.rows()["A001"]["needs_fix"])
        self.assertEqual(self.rows()["A001"]["candidates"][0]["review"],"未確認")
    def test_missing_or_conflicting_target_unconfirmed(self):
        review=self.snapshot["prs"][0]["reviews"][0]
        review["body"]=review["body"].replace("- 対象HEAD: "+"b"*40,"")
        self.assertFalse(self.rows()["A001"]["needs_fix"])
        review["body"]+="\n- 対象HEAD: "+"b"*40+"\n- 対象HEAD: "+"c"*40
        self.assertFalse(self.rows()["A001"]["needs_fix"])
    def test_only_submitted_review_states(self):
        review = self.snapshot["prs"][0]["reviews"][0]
        for state, submitted in [("PENDING", None), ("PENDING", "2026-12-29T00:00:00Z"),
                                 ("DISMISSED", "2026-12-29T00:00:00Z"),
                                 ("UNKNOWN", "2026-12-29T00:00:00Z"), ("COMMENTED", None),
                                 ("COMMENTED", "not a timestamp"), ("COMMENTED", "2026-12-29")]:
            with self.subTest(state=state, submitted=submitted):
                review.update(state=state, submitted_at=submitted)
                self.assertFalse(self.rows()["A001"]["needs_fix"])
                self.assertEqual(self.rows()["A001"]["candidates"][0]["review"], "未確認")
        for state in ["COMMENTED", "APPROVED", "CHANGES_REQUESTED"]:
            review.update(state=state, submitted_at="2026-12-29T00:00:00Z")
            self.assertTrue(self.rows()["A001"]["needs_fix"])
    def test_pending_positive_cannot_hide_submitted_negative(self):
        pr = self.snapshot["prs"][0]
        pr["reviews"].append({**pr["reviews"][0], "id":2, "state":"PENDING", "submitted_at":None,
                              "body":pr["reviews"][0]["body"].replace("不合格","合格")})
        self.assertTrue(self.rows()["A001"]["needs_fix"])
    def test_uppercase_stem_and_japanese_adjacent_id(self):
        pr = self.snapshot["prs"][0]
        pr["title"] = "カードA010を修復"
        pr["files"][0]["filename"] = "src/cards/per_card/A010.rs"
        row = self.rows()["A010"]
        self.assertEqual(row["status"], "PR提出済")
        self.assertTrue(row["needs_fix"])
    def test_explicit_card_field_over_title_mention(self):
        pr = self.snapshot["prs"][0]
        pr.update(title="A001 with A005", body="Card: A001")
        pr["files"].append({"filename":"src/cards/per_card/A005.rs","status":"modified"})
        pr["changed_files"] = 2
        self.snapshot["prs"][1]["reviews"] = []
        self.assertTrue(self.rows()["A001"]["needs_fix"])
        self.assertFalse(self.rows()["A005"]["needs_fix"])
        self.assertEqual([p["number"] for p in self.rows()["A005"]["candidates"]], [2])
    def test_added_auxiliary_file_not_review_target(self):
        pr = self.snapshot["prs"][0]
        pr.update(title="A001 with A010", body="Cards：A001")
        pr["files"].append({"filename":"src/cards/per_card/A010.rs","status":"added"})
        pr["changed_files"] = 2
        row = self.rows()["A010"]
        self.assertEqual(row["status"], "PR提出済")
        self.assertFalse(row["needs_fix"])
        self.assertEqual(row["candidates"][0]["review"], "未確認")
    def test_duplicate_file_snapshot_denied(self):
        pr = self.snapshot["prs"][0]
        pr["files"].append(dict(pr["files"][0]))
        pr["changed_files"] = 2
        with self.assertRaises(ValueError):
            project(self.snapshot)
    def test_foreign_or_missing_check_head_not_current(self):
        pr = self.snapshot["prs"][0]
        pr["checks"] = [
            {"id":1,"app":{"id":7},"name":"Rust","status":"completed","conclusion":"failure","head_sha":"b"*40},
            {"id":2,"app":{"id":7},"name":"Rust","status":"completed","conclusion":"success","head_sha":"c"*40},
            {"id":3,"app":{"id":7},"name":"Browser","status":"completed","conclusion":"failure","head_sha":"c"*40},
            {"id":4,"app":{"id":7},"name":"Ledger","status":"in_progress","conclusion":None},
        ]
        candidate = self.rows()["A001"]["candidates"][0]
        self.assertEqual(candidate["checks_failed"], ["Rust"])
        self.assertEqual(candidate["checks_pending"], [])
        self.assertEqual(candidate["checks_unverified"], ["Browser","Ledger","Rust"])
    def test_nonopen_denied(self):
        self.snapshot["prs"][0]["state"]="closed"
        with self.assertRaises(ValueError): project(self.snapshot)

if __name__ == '__main__':
    unittest.main()
