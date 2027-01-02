"""Main push Rust CI batching gate.

Main pushes verify once per UTC 4-hour bucket. The gate skips pushes that are
no longer the current main head and pushes whose bucket already has a
successful verification tag (recorded by the gate job after lint and unit
tests pass). Verification runs otherwise; if it is cancelled or fails, the
next push in the bucket retries.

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

    def _request(self, method: str, url: str, payload: dict | None = None):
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

    def tag_exists(self, ref: str) -> bool:
        name = ref.removeprefix("refs/tags/")
        refs = self._request("GET", f"{self.base}/git/matching-refs/tags/{name}")
        return bool(refs)

    def create_tag(self, ref: str, sha: str) -> str:
        try:
            self._request("POST", f"{self.base}/git/refs", {"ref": ref, "sha": sha})
            return "created"
        except urllib.error.HTTPError as exc:
            if exc.code == 422:
                return "exists"
            raise


def evaluate(head_sha: str, now: dt.datetime, main_sha_fn, tag_exists_fn) -> tuple[bool, str]:
    try:
        current = main_sha_fn()
    except Exception as exc:
        return True, f"head check failed ({exc}); verifying anyway"
    if current != head_sha:
        return False, f"superseded by {current[:12]}"
    ref = tag_ref(now)
    try:
        exists = tag_exists_fn(ref)
    except Exception as exc:
        return True, f"bucket lookup failed ({exc}); verifying anyway"
    if exists:
        return False, f"bucket already verified ({ref})"
    return True, f"bucket pending verification ({ref})"


def write_outputs(due: bool, ref: str) -> str:
    value = "true" if due else "false"
    path = os.environ.get("GITHUB_OUTPUT")
    if path:
        with open(path, "a", encoding="utf-8") as handle:
            handle.write(f"due={value}\n")
            handle.write(f"bucket_ref={ref if due else ''}\n")
    return value


def record(ref: str, sha: str, create_fn) -> str:
    if not ref or not sha:
        print("main batch record: missing ref or sha; nothing to record")
        return "skipped"
    try:
        result = create_fn(ref, sha)
    except Exception as exc:
        print(f"main batch record: failed ({exc}); continuing")
        return "error"
    print(f"main batch record: {result} ({ref})")
    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--now", help="ISO-8601 time used for the bucket (testing only)")
    parser.add_argument("--record", action="store_true", help="Create the bucket tag after verification passes")
    args = parser.parse_args(argv)
    repo = os.environ.get("GITHUB_REPOSITORY", "")
    sha = os.environ.get("GITHUB_SHA", "")
    token = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN", "")
    if args.record:
        ref = os.environ.get("MAIN_BATCH_REF", "")
        if not repo or not token:
            print("main batch record: missing environment; skipping")
            return 0
        api = GitHubApi(repo, token)
        record(ref, sha, api.create_tag)
        return 0
    if args.now:
        now = dt.datetime.fromisoformat(args.now)
        if now.tzinfo is None:
            now = now.replace(tzinfo=dt.timezone.utc)
    else:
        now = dt.datetime.now(dt.timezone.utc)
    if not sha or not repo or not token:
        due, reason = True, "missing environment; verifying anyway"
        ref = tag_ref(now)
    else:
        api = GitHubApi(repo, token)
        due, reason = evaluate(sha, now, api.main_sha, api.tag_exists)
        ref = tag_ref(now)
    print(f"main batch gate: due={'true' if due else 'false'} ({reason})")
    write_outputs(due, ref)
    return 0


if __name__ == "__main__":
    sys.exit(main())
