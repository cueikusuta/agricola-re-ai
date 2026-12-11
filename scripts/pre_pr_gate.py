"""Shared local card checks for the Bash and PowerShell entry points."""

import argparse
from pathlib import Path
import re
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def test_args(target):
    if (ROOT / "tests" / f"{target}.rs").is_file():
        return ["--test", target]
    return ["--lib", target]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, add_help=False)
    parser.add_argument("target", help="integration test stem or library test filter")
    target = parser.parse_args(argv).target
    if not target.strip() or target.startswith("-") or "/" in target or "\\" in target:
        parser.error("expected a non-empty test name, not a path or option")

    test = ["cargo", "test", "--locked", *test_args(target)]
    steps = [
        ["cargo", "fmt", "--all", "--", "--check"],
        ["cargo", "clippy", "--locked", "--all-targets", "--all-features", "--", "-D", "warnings"],
        test,
        [sys.executable, "scripts/validate_bga_card_specs.py"],
        [sys.executable, "scripts/card_verification_blockers.py"],
        [sys.executable, "scripts/validate_card_catalog.py"],
    ]
    for index, command in enumerate(steps, 1):
        print(f"[{index}/{len(steps)}]", *command, flush=True)
        result = subprocess.run(command, cwd=ROOT, stdout=subprocess.PIPE if command is test else None)
        if command is test:
            print(result.stdout.decode("utf-8", errors="replace"), end="", flush=True)
        if result.returncode:
            return result.returncode
        # libtest exits successfully even when a filter matches nothing.
        if command is test and not re.search(rb"(?m)^test result: ok\. [1-9]\d* passed;", result.stdout):
            print(f"No passing tests confirmed for {target!r}. Use the exact tests/<name>.rs "
                  "stem (e.g. a006_storage_barn) or a case-sensitive library filter.", file=sys.stderr)
            return 1

    print(f"All pre-PR local gates passed for '{target}'.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
