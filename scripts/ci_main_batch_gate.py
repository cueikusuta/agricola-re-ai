"""Main push Rust CI batching gate.

Main pushes verify once per UTC 4-hour bucket. The first push of a bucket
creates a claim tag and runs the main path; later pushes in the same bucket
skip the Rust jobs. A push that is no longer the current main head is skipped
before claiming the bucket, so it does not consume the bucket slot.

The gate fails open: if GitHub API calls fail, verification still runs.
"""

from __future__ import annotations

import argparse
import datetime as dt
import json
import os
import sys
import urllib.error
import urllib.request

BUCKET_HOURS = 4


def bucket_name(now: dt.datetime) -> str:
    utc = now.astimezone(dt.timezone.utc)
    hour = (utc.hour // BUCKET_HOURS) * BUCKET_HOURS
    return f"{utc.strftime('%Y-%m-%d')}T{hour:02d}"


def tag_ref(now: dt.datetime) -> str:
    return f"refs/tags/ci-main-batch/{bucket_name(now)}"


class GitHubApi:
    def __init__(self, repo: str, token: str) -> None:
        self.repo = repo
        self.token = token
        self.base = f"https://api.github.com/repos/{repo}"

    def _request(self, method: str, url: str, payload: dict | None = None) -> dict:
        data = json.dumps(payload).encode("utf-8") if payload is not None else None
        request = urllib.request.Request(
            url,
            data=data,
            method=method,
            headers={
                "Authorization": f"Bearer {self.token}",
                "Accept": "application/vnd.github+json",
                "User-Agent": "ci-main-batch-gate",
                "X-GitHub-Api-Version": "2022-11-28",
            },
        )
        with urllib.request.urlopen(request, timeout=30) as response:
            body = response.read().decode("utf-8", "replace")
            return json.loads(body) if body else {}

    def main_sha(self) -> str:
        return self._request("GET", f"{self.base}/git/ref/heads/main")["object"]["sha"]

    def claim_tag(self, ref: str, sha: str) -> str:
        try:
            self._request("POST", f"{self.base}/git/refs", {"ref": ref, "sha": sha})
            return "claimed"
        except urllib.error.HTTPError as exc:
            if exc.code == 422:
                return "exists"
            raise


def evaluate(head_sha: str, now: dt.datetime, main_sha_fn, claim_fn) -> tuple[bool, str]:
    try:
        current = main_sha_fn()
    except Exception as exc:
        return True, f"head check failed ({exc}); verifying anyway"
    if current != head_sha:
        return False, f"superseded by {current[:12]}"
    ref = tag_ref(now)
    try:
        result = claim_fn(ref)
    except Exception as exc:
        return True, f"bucket claim failed ({exc}); verifying anyway"
    if result == "exists":
        return False, f"bucket already claimed ({ref})"
    return True, f"bucket claimed ({ref})"


def write_output(due: bool) -> str:
    value = "true" if due else "false"
    path = os.environ.get("GITHUB_OUTPUT")
    if path:
        with open(path, "a", encoding="utf-8") as handle:
            handle.write(f"due={value}\n")
    return value


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--now", help="ISO-8601 time used for the bucket (testing only)")
    args = parser.parse_args(argv)
    if args.now:
        now = dt.datetime.fromisoformat(args.now)
        if now.tzinfo is None:
            now = now.replace(tzinfo=dt.timezone.utc)
    else:
        now = dt.datetime.now(dt.timezone.utc)
    sha = os.environ.get("GITHUB_SHA", "")
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN", "")
    if not sha or not repo or not token:
        due, reason = True, "missing environment; verifying anyway"
    else:
        api = GitHubApi(repo, token)
        due, reason = evaluate(sha, now, api.main_sha, lambda ref: api.claim_tag(ref, sha))
    print(f"main batch gate: due={'true' if due else 'false'} ({reason})")
    write_output(due)
    return 0


if __name__ == "__main__":
    sys.exit(main())
