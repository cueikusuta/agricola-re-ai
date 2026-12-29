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
        self.snapshot["prs"][3]["checks"]=[{"name":"Rust","status":"completed","conclusion":"failure"}]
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
            {"id":1,"app":{"id":7},"name":"Rust","status":"completed","conclusion":"failure"},
            {"id":2,"app":{"id":7},"name":"Rust","status":"completed","conclusion":"success"}]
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
    def test_nonopen_denied(self):
        self.snapshot["prs"][0]["state"]="closed"
        with self.assertRaises(ValueError): project(self.snapshot)

if __name__ == '__main__':
    unittest.main()
