#!/usr/bin/env python3
"""Check whether a pull request head is still current after a short debounce."""

from __future__ import annotations

import argparse
import os
import string
import subprocess
import sys
import time


def write_output(name: str, value: str) -> None:
    path = os.environ.get("GITHUB_OUTPUT")
    if not path:
        return
    with open(path, "a", encoding="utf-8") as output:
        output.write(f"{name}={value}\n")


def valid_sha(value: str) -> bool:
    return len(value) == 40 and all(ch in string.hexdigits for ch in value)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--repo", required=True)
    parser.add_argument("--pr-number", required=True, type=int)
    parser.add_argument("--head-sha", required=True)
    parser.add_argument("--delay", type=float, default=30.0)
    args = parser.parse_args(argv)

    if args.delay > 0:
        time.sleep(args.delay)

    expected = args.head_sha.lower()
    if not valid_sha(expected):
        print("Invalid event head SHA; running full verification")
        write_output("stale", "false")
        return 0

    query = f"repos/{args.repo}/pulls/{args.pr_number}"
    try:
        current = subprocess.check_output(
            ["gh", "api", query, "--jq", ".head.sha"],
            text=True,
            stderr=subprocess.PIPE,
        ).strip().lower()
    except (subprocess.CalledProcessError, OSError) as exc:
        print(f"Unable to verify current PR head; running full verification: {exc}")
        write_output("stale", "false")
        return 0

    if not valid_sha(current):
        print("PR API returned an invalid head SHA; running full verification")
        write_output("stale", "false")
        return 0

    stale = current != expected
    write_output("stale", "true" if stale else "false")
    if stale:
        print(f"PR head moved from {expected} to {current}; skipping heavy jobs")
    else:
        print(f"PR head {current} is current; continuing with heavy jobs")
    return 0


if __name__ == "__main__":
    sys.exit(main())
