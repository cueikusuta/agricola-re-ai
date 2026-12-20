"""Optional Python-only card checks for the Bash and PowerShell entry points."""

import argparse
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, add_help=False)
    parser.add_argument("target", help="card or module label")
    target = parser.parse_args(argv).target
    if not target.strip() or target.startswith("-") or "/" in target or "\\" in target:
        parser.error("expected a non-empty test name, not a path or option")

    for script in ("validate_bga_card_specs", "card_verification_blockers", "validate_card_catalog"):
        result = subprocess.run([sys.executable, f"scripts/{script}.py"], cwd=ROOT)
        if result.returncode:
            return result.returncode
    print(f"Python checks passed for {target}. Rust unverified. Push and check GitHub Actions on the PR HEAD.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
