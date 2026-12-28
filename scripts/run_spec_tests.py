"""Select Cargo integration tests that reference the card spec directory.

Also runs the Rust library unit tests: per-card unit tests read
data/bga-card-specs/*.json directly (e.g. implementation_status), so a
data-specs-only change must also run them or the PR CI can pass while
main's `cargo test (unit)` fails.
"""

import os
from pathlib import Path
import subprocess


def test_args(tests: Path) -> list[str]:
    args = []
    for source in sorted(tests.rglob("*.rs")):
        # Ignore standalone line comments (many tests cite a spec as background).
        if not any("bga-card-specs" in line and not line.lstrip().startswith("//")
                   for line in source.read_text(encoding="utf-8").splitlines()):
            continue
        if source.parent != tests:
            # A shared module may be imported by multiple test binaries.
            return ["--tests"]
        args.extend(["--test", source.stem])
    if not args:
        raise RuntimeError("No integration test references bga-card-specs")
    return args


def lib_args() -> list[str]:
    return ["--lib"]


if __name__ == "__main__":
    if os.environ.get("GITHUB_ACTIONS") != "true":
        raise SystemExit("Push and use GitHub Actions for Rust tests.")
    # One cargo invocation builds the spec integration targets and the lib test
    # binary in parallel; two invocations paid two sequential builds (measured
    # 2026-12-28: 173s for the integration targets, then 270s for --lib). The
    # ci-test-unit profile (opt-level 0) trades test runtime for build time:
    # measured 93s build + 112s run here vs 261s build + 60s run with ci-test.
    command = ["cargo", "nextest", "run", "--cargo-profile", "ci-test-unit", "--locked",
               *test_args(Path("tests")), *lib_args()]
    print("Running", command, flush=True)
    subprocess.run(command, check=True)
