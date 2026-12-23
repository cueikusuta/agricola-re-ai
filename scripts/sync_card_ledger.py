#!/usr/bin/env python3
"""台帳と仕様JSONの implementation_status をコードの実態から機械的に同期する。

判定（16棚卸しの4区分に対応）:
* 定義なし → not_started
* 定義あり・既定レジストリ未登録、または登録済みだが配線なし → in_progress
* 登録済み・配線あり・所有テストなし → implemented
* 登録済み・配線あり・所有テストあり → tested

定義と登録の判定は scripts/card_impl_diff.py の静的解析を再利用する。
配線なしの判定は src/registry.rs の has_unwired_gameplay_effect を
その場で解析して使う（手書きの複製を持たない）。
所有テストの証拠は整合ゲート（scripts/check_bga_card_status_consistency.py）
と同じ SourceIndex を使う。ゲートが「tested と記録してよい」と認める
証拠と同期の昇格条件を一致させるためである。

台帳（data/bga-card-base-ledger.csv）と仕様JSON
（data/bga-card-specs/<ID>.json の review.implementation_status）の
両方を同じ値へそろえる。仕様JSONは該当フィールドだけを文字列置換で
書き換え、他の整形には触らない。台帳は implementation_status 列だけを
変える。手作業の状態更新はこのスクリプトの結果で上書きされる
（マージ後の ledger-sync ワークフローが同期PRを出す）。

Usage::

    python3 scripts/sync_card_ledger.py            # 台帳と仕様JSONを書き換える
    python3 scripts/sync_card_ledger.py --check    # 差分があれば exit 1
    python3 scripts/sync_card_ledger.py --report   # 内訳だけ表示する
"""
from __future__ import annotations

import argparse
import csv
import io
import re
import sys
from collections import Counter
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.card_impl_diff import collect_sources, index_cards  # noqa: E402

sys.path.insert(0, str(ROOT / "scripts"))
from check_bga_card_status_consistency import SourceIndex  # noqa: E402

LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS_DIR = ROOT / "data" / "bga-card-specs"
REGISTRY_RS = ROOT / "src" / "registry.rs"

SPEC_STATUS_RE = re.compile(r'("implementation_status"\s*:\s*")([a-z_]+)(")')


def _snake_case(name: str) -> str:
    """`MultiType` -> `multi_type`。card_impl_diff の kind 文字列に合わせる。"""
    return re.sub(r"(?<=[a-z0-9])(?=[A-Z])|(?<=[A-Z])(?=[A-Z][a-z])", "_", name).lower()


def parse_unwired_rule(
    registry_text: str,
) -> tuple[set[str], set[str], set[str], set[str]]:
    """has_unwired_gameplay_effect から
    (常時配線なしID, 配線なし変種, 配線なしPassive規則, 配線なし種別) を読む。

    関数本体だけを波括弧で切り出す。固定長スライスだと後続関数まで
    読み込んでしまい、次関数の ID 比較を誤って拾うおそれがある。
    """
    start = registry_text.find("fn has_unwired_gameplay_effect")
    if start < 0:
        raise ValueError("has_unwired_gameplay_effect not found in src/registry.rs")
    opening = registry_text.find("{", start)
    if opening < 0:
        raise ValueError("has_unwired_gameplay_effect body not found")
    depth = 0
    for cursor in range(opening, len(registry_text)):
        if registry_text[cursor] == "{":
            depth += 1
        elif registry_text[cursor] == "}":
            depth -= 1
            if depth == 0:
                body = registry_text[start : cursor + 1]
                break
    else:  # pragma: no cover - malformed source
        raise ValueError("has_unwired_gameplay_effect body is not closed")
    always_ids = set(re.findall(r'external_id\s*==\s*"([A-E][0-9]{3})"', body))
    unwired_kinds = {
        _snake_case(kind)
        for kind in re.findall(r"self\.kind\s*==\s*[\w:]*CardKind::([A-Za-z0-9_]+)", body)
    }
    variants: set[str] = set()
    passive_rules: set[str] = set()
    marker = body.find("matches!(")
    if marker >= 0:
        depth = 0
        end = marker + len("matches!(")
        cursor = end
        while cursor < len(body):
            char = body[cursor]
            if char == "(":
                depth += 1
            elif char == ")":
                if depth == 0:
                    break
                depth -= 1
            cursor += 1
        segment = re.sub(r"//[^\n]*", "", body[end:cursor])
        passive_rules = set(re.findall(r"PassiveRule::([A-Za-z0-9_]+)", segment))
        # 先頭の `effect,` を落とし、`|` で分けた各パターンの先頭の識別子を変種名とする
        segment = segment.split(",", 1)[1] if "," in segment else segment
        for part in segment.split("|"):
            token = re.search(r"[A-Z][A-Za-z0-9_]*", part)
            if token and token.group(0) != "PassiveRule":
                variants.add(token.group(0))
    return always_ids, variants, passive_rules, unwired_kinds


def is_unwired(card_id: str, definitions: list[dict], rule) -> bool:
    always_ids, variants, passive_rules, unwired_kinds = rule
    if card_id in always_ids:
        return True
    for definition in definitions:
        if definition.get("kind") in unwired_kinds:
            return True
        names = set(definition.get("variants") or [])
        if names & variants:
            return True
        if "Passive" in names and passive_rules:
            text = definition.get("effects_text") or ""
            if any(rule_name in text for rule_name in passive_rules):
                return True
    return False


def owning_test_evidence() -> set[str]:
    """整合ゲートと同じ所有テスト証拠（SourceIndex.tested のカード集合）。"""
    index = SourceIndex()
    return set(index.tested)


def derive_status(
    card_id: str,
    definitions: list[dict],
    rule,
    evidence: set[str],
) -> str:
    if not definitions:
        return "not_started"
    registered = any(d.get("in_default_registry") for d in definitions)
    if not registered:
        return "in_progress"
    if is_unwired(card_id, definitions, rule):
        return "in_progress"
    if card_id in evidence:
        return "tested"
    return "implemented"


def load_spec_statuses() -> dict[str, tuple[Path, bytes, str]]:
    """card_id -> (path, raw_bytes, current_status)。改行コードを保つためバイトで持つ。"""
    specs: dict[str, tuple[Path, bytes, str]] = {}
    for path in sorted(SPECS_DIR.glob("*.json")):
        raw = path.read_bytes()
        hits = SPEC_STATUS_RE.findall(raw.decode("utf-8"))
        if len(hits) != 1:
            raise ValueError(f"{path.name}: implementation_status が {len(hits)} 件")
        specs[path.stem] = (path, raw, hits[0][1])
    return specs


def load_ledger(path: Path = LEDGER) -> tuple[list[str], list[dict[str, str]], str]:
    raw = path.read_bytes()
    text = raw.decode("utf-8")
    newline = "\r\n" if "\r\n" in text else "\n"
    reader = csv.DictReader(io.StringIO(text))
    fieldnames = list(reader.fieldnames or [])
    rows = list(reader)
    return fieldnames, rows, newline


def sync(*, check: bool, report_only: bool) -> int:
    sources = collect_sources()
    definitions, _registry = index_cards(sources)
    by_card: dict[str, list[dict]] = {}
    for definition in definitions:
        by_card.setdefault(definition["card_id"], []).append(definition)

    rule = parse_unwired_rule(REGISTRY_RS.read_text(encoding="utf-8"))
    # Passive は規則名（HardworkingManPersonalSpace）で判定する。汎用変種に
    # 入れると Passive 効果を持つ全カードが配線なしになる。
    rule = (rule[0], rule[1] - {"Passive"}, rule[2], rule[3])
    evidence = owning_test_evidence()

    fieldnames, rows, newline = load_ledger()
    if "implementation_status" not in fieldnames:
        print("ledger has no implementation_status column", file=sys.stderr)
        return 2
    try:
        specs = load_spec_statuses()
    except ValueError as exc:
        print(f"spec status load failed: {exc}", file=sys.stderr)
        return 2

    transitions: Counter = Counter()
    changed: list[tuple[str, str, str]] = []
    spec_changed: list[tuple[str, str, str]] = []
    derived_counts: Counter = Counter()
    for row in rows:
        card_id = row["card_id"]
        current = row["implementation_status"]
        derived = derive_status(card_id, by_card.get(card_id, []), rule, evidence)
        derived_counts[derived] += 1
        if derived != current:
            transitions[(current, derived)] += 1
            changed.append((card_id, current, derived))
            row["implementation_status"] = derived
        spec = specs.get(card_id)
        if spec is not None and spec[2] != derived:
            spec_changed.append((card_id, spec[2], derived))

    defined = len(by_card)
    registered = sum(
        1 for defs in by_card.values() if any(d.get("in_default_registry") for d in defs)
    )
    dispatchable = sum(
        1
        for card_id, defs in by_card.items()
        if any(d.get("in_default_registry") for d in defs)
        and not is_unwired(card_id, defs, rule)
    )
    print(f"定義あり {defined} / 登録済み {registered} / 配布可能 {dispatchable}")
    print("同期後の状態: " + ", ".join(f"{k} {derived_counts[k]}" for k in sorted(derived_counts)))
    if transitions:
        print("台帳の遷移:")
        for (before, after), count in sorted(transitions.items()):
            print(f"  {before} -> {after}: {count}")
    else:
        print("台帳の遷移なし（台帳は実態と一致）")
    print(f"仕様JSONの更新: {len(spec_changed)}件")

    if report_only:
        for card_id, before, after in changed:
            print(f"  台帳 {card_id}: {before} -> {after}")
        for card_id, before, after in spec_changed:
            print(f"  仕様 {card_id}: {before} -> {after}")
        return 0
    if check:
        return 1 if (changed or spec_changed) else 0
    if changed:
        buffer = io.StringIO()
        writer = csv.DictWriter(buffer, fieldnames=fieldnames, lineterminator=newline)
        writer.writeheader()
        writer.writerows(rows)
        LEDGER.write_bytes(buffer.getvalue().encode("utf-8"))
        print(f"{LEDGER} を更新した（{len(changed)}行）")
    for card_id, _before, after in spec_changed:
        path, raw, _current = specs[card_id]
        text = raw.decode("utf-8")
        updated = SPEC_STATUS_RE.sub(lambda m: f"{m.group(1)}{after}{m.group(3)}", text, count=1)
        path.write_bytes(updated.encode("utf-8"))
    if spec_changed:
        print(f"仕様JSONを更新した（{len(spec_changed)}件）")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="差分があれば exit 1")
    parser.add_argument("--report", action="store_true", help="内訳と変更カードを表示するだけ")
    args = parser.parse_args(argv)
    return sync(check=args.check, report_only=args.report)


if __name__ == "__main__":
    raise SystemExit(main())
