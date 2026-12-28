import unittest

from scripts.card_audit_script_suite_proof import verified

HEAD = "a" * 40
BASE = "b" * 40
PR = "4213"


def payloads(
    *,
    base=BASE,
    path=".github/workflows/script-tests.yml",
    event="pull_request",
    check_conclusion="success",
    run_conclusion="success",
    job_conclusion="success",
):
    check = {
        "name": "Python unittest discovery",
        "status": "completed",
        "conclusion": check_conclusion,
        "details_url": "https://github.com/owner/repo/actions/runs/123/job/456",
    }
    run = {
        "event": event,
        "path": path,
        "head_sha": HEAD,
        "status": "completed",
        "conclusion": run_conclusion,
        "pull_requests": [
            {
                "number": 4213,
                "head": {"sha": HEAD},
                "base": {"sha": base},
            }
        ],
    }
    job = {
        "id": 456,
        "name": "Python unittest discovery",
        "head_sha": HEAD,
        "status": "completed",
        "conclusion": job_conclusion,
    }
    return check, run, job


def api_for(check, run, job):
    def api(_repo, endpoint):
        if "check-runs" in endpoint:
            return {"check_runs": [check]}
        if endpoint.endswith("/jobs?per_page=100"):
            return {"jobs": [job]}
        return run

    return api


class CardAuditScriptSuiteProofTests(unittest.TestCase):
    def test_accepts_successful_script_run_for_same_pr_merge_tree(self):
        check, run, job = payloads()
        self.assertTrue(verified("owner/repo", PR, HEAD, BASE, api_for(check, run, job)))

    def test_rejects_other_base_or_workflow_or_failed_run(self):
        for overrides in (
            {"base": "c" * 40},
            {"path": ".github/workflows/card-audits.yml"},
            {"event": "push"},
            {"run_conclusion": "failure"},
            {"job_conclusion": "failure"},
            {"check_conclusion": "failure"},
        ):
            with self.subTest(overrides=overrides):
                check, run, job = payloads(**overrides)
                self.assertFalse(
                    verified("owner/repo", PR, HEAD, BASE, api_for(check, run, job))
                )

    def test_api_errors_fall_back_to_running_tests(self):
        def api(_repo, _endpoint):
            raise RuntimeError("API unavailable")

        self.assertFalse(verified("owner/repo", PR, HEAD, BASE, api))


if __name__ == "__main__":
    unittest.main()
