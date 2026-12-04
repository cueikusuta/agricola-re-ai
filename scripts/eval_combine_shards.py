#!/usr/bin/env python3
"""Validate independent eval_harness runs and report their combined blocks.

Each original manifest, pre-manifest and JSONL remains the authoritative
record. The aggregate manifest exists only in memory and is not a run record.
"""
import argparse
import copy
import json
from pathlib import Path

from eval_report import RunError, load_run, render_markdown, validate_and_report, validate_rows


def combine(roots: list[Path], first_block: int, blocks: int) -> dict:
    if not roots or blocks < 1 or first_block < 0:
        raise RunError("need shard roots and a positive, nonnegative block range")
    original = None
    rows = []
    sources = []
    identities = (
        "schema_version", "harness", "code_sha", "condition_id", "condition_parts", "players", "cards",
        "card_set_count", "card_set_hash", "additional_action_space", "draft", "arms",
        "compute_budget", "comparison_design", "preregistration", "run_mode",
        "strength_claim_allowed", "engine_version",
    )
    for root in roots:
        manifest, shard_rows = load_run(root)
        pre = json.loads((root / "run-manifest.pre.json").read_text(encoding="utf-8"))
        for key in ("code_sha", "condition_id", "condition_parts", "seeds", "players", "cards",
                    "card_set_count", "card_set_hash", "draft"):
            if key not in pre or key not in manifest or pre[key] != manifest[key]:
                raise RunError(f"{root}: pre-manifest {key} mismatch")
        validate_rows(manifest, shard_rows)
        if original is None:
            original = manifest
        else:
            for key in identities:
                if manifest.get(key) != original.get(key):
                    raise RunError(f"{root}: incompatible manifest field {key}")
            for key in ("seed_start", "draft_seed_start"):
                if manifest["seeds"][key] != original["seeds"][key]:
                    raise RunError(f"{root}: incompatible seed field {key}")
        sources.append({"root": str(root), "run_id": manifest.get("run_id"),
                        "first_block": manifest["seeds"]["first_block"],
                        "blocks": manifest["seeds"]["blocks"],
                        "pre_manifest_sha256": manifest["preregistration_sha256"]})
        rows.extend(shard_rows)
    combined = copy.deepcopy(original)
    combined["seeds"]["first_block"] = first_block
    combined["seeds"]["blocks"] = blocks
    report = validate_and_report(combined, rows)
    report["source"]["run_id"] = None
    report["source"]["aggregation"] = "derived from independently validated original runs"
    report["source"]["shards"] = sources
    return report


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("roots", nargs="+", type=Path)
    parser.add_argument("--first-block", type=int, default=0)
    parser.add_argument("--blocks", type=int, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        report = combine(args.roots, args.first_block, args.blocks)
    except (RunError, OSError, ValueError) as error:
        parser.exit(1, f"aggregate failed: {error}\n")
    args.output.mkdir(parents=True, exist_ok=True)
    (args.output / "report.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (args.output / "report.md").write_text(render_markdown(report), encoding="utf-8")


if __name__ == "__main__":
    main()
