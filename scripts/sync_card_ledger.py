#!/usr/bin/env python3
"""台帳の implementation_status をコードの実態から機械的に同期する。

判定（16棚卸しの4区分に対応）:
* 定義なし → not_started
* 定義あり・既定レジストリ未登録、または登録済みだが配線なし → in_progress
* 登録済み・配線あり・シナリオテストの証拠なし → implemented
* 登録済み・配線あり・シナリオテストの証拠あり → tested

定義と登録の判定は scripts/card_impl_diff.py の静的解析を再利用する。
配線なしの判定は src/registry.rs の has_unwired_gameplay_effect を
その場で解析して使う（手書きの複製を持たない）。
シナリオテストの証拠は、カードIDを含むテストファイル名、または
テストコード内の `fn <小文字ID>_` / `"<ID>"` 参照で数える。

implementation_status 以外の列は触らない。手作業の状態更新はこの
スクリプトの結果で上書きされる（マージ後の ledger-sync ワークフローが
同期PRを出す）。

Usage::

    python3 scripts/sync_card_ledger.py            # 台帳を書き換える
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

LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
REGISTRY_RS = ROOT / "src" / "registry.rs"

CARD_ID_RE = re.compile(r"\b[A-E][0-9]{3}\b")


def parse_unwired_rule(registry_text: str) -> tuple[set[str], set[str], set[str]]:
    """has_unwired_gameplay_effect から (常時配線なしID, 配線なし変種, 配線なしPassive規則) を読む。"""
    start = registry_text.find("fn has_unwired_gameplay_effect")
    if start < 0:
        raise ValueError("has_unwired_gameplay_effect not found in src/registry.rs")
    body = registry_text[start:start + 4000]
    always_ids = set(re.findall(r'external_id\s*==\s*"([A-E][0-9]{3})"', body))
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
    return always_ids, variants, passive_rules


def is_unwired(card_id: str, definitions: list[dict], rule) -> bool:
    always_ids, variants, passive_rules = rule
    if card_id in always_ids:
        return True
    for definition in definitions:
        names = set(definition.get("variants") or [])
        if names & variants:
            return True
        if "Passive" in names and passive_rules:
            text = definition.get("effects_text") or ""
            if any(rule_name in text for rule_name in passive_rules):
                return True
    return False


def scenario_test_evidence(root: Path = ROOT) -> set[str]:
    """シナリオテストの証拠があるカードID集合。

    証拠は、シナリオテスト置き場（tests/card_scenarios/、tests/ 直下の
    カード別ファイル、src 配下の *_scenario*.rs）における、ファイル名の
    カードID・カードID文字列リテラル・`fn <小文字ID>_` のいずれか。
    src の単体テスト（band テスト等）は数えない。実装の単体テストは
    ほぼ全ての実装済みカードにあるため、仕様検証の証拠にならない。
    """
    evidence: set[str] = set()
    files: list[Path] = []
    scenarios = root / "tests" / "card_scenarios"
    if scenarios.is_dir():
        files.extend(sorted(scenarios.glob("*.rs")))
    tests_dir = root / "tests"
    if tests_dir.is_dir():
        files.extend(sorted(tests_dir.glob("*.rs")))
    src_dir = root / "src"
    if src_dir.is_dir():
        files.extend(p for p in sorted(src_dir.rglob("*.rs")) if "_scenario" in p.name)
    for path in files:
        for match in re.findall(r"[a-e][0-9]{3}", path.name.lower()):
            evidence.add(match.upper())
        try:
            text = path.read_text(encoding="utf-8", errors="ignore")
        except OSError:
            continue
        for match in re.findall(r'"([A-E][0-9]{3})"', text):
            evidence.add(match)
        for match in re.findall(r"fn\s+([a-e][0-9]{3})_", text):
            evidence.add(match.upper())
    return evidence


def derive_status(
    card_id: str,
    definitions: list[dict],
    rule,
    evidence: set[str],
    current: str,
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
    # 台帳testedだがシナリオ証拠を機械確認できないカードは下げない。
    # 共有テストファイルでの検証など、証拠の形が検出範囲外のものがある。
    # 下げるのはコード状態と矛盾するとき（未登録・配線なし・定義なし）だけ。
    if current == "tested":
        return "tested"
    return "implemented"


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
    rule = (rule[0], rule[1] - {"Passive"}, rule[2])
    evidence = scenario_test_evidence()

    fieldnames, rows, newline = load_ledger()
    if "implementation_status" not in fieldnames:
        print("ledger has no implementation_status column", file=sys.stderr)
        return 2

    transitions: Counter = Counter()
    changed: list[tuple[str, str, str]] = []
    derived_counts: Counter = Counter()
    unconfirmed_tested: list[str] = []
    for row in rows:
        card_id = row["card_id"]
        current = row["implementation_status"]
        derived = derive_status(card_id, by_card.get(card_id, []), rule, evidence, current)
        derived_counts[derived] += 1
        if derived == "tested" and card_id not in evidence:
            unconfirmed_tested.append(card_id)
        if derived != current:
            transitions[(current, derived)] += 1
            changed.append((card_id, current, derived))
            row["implementation_status"] = derived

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
        print("遷移:")
        for (before, after), count in sorted(transitions.items()):
            print(f"  {before} -> {after}: {count}")
    else:
        print("遷移なし（台帳は実態と一致）")
    if unconfirmed_tested:
        print(
            f"testedだがシナリオ証拠を機械確認できないカード {len(unconfirmed_tested)}枚"
            "（下げていない）: " + ", ".join(unconfirmed_tested)
        )

    if report_only:
        for card_id, before, after in changed:
            print(f"  {card_id}: {before} -> {after}")
        return 0
    if check:
        return 1 if changed else 0
    if changed:
        buffer = io.StringIO()
        writer = csv.DictWriter(buffer, fieldnames=fieldnames, lineterminator=newline)
        writer.writeheader()
        writer.writerows(rows)
        LEDGER.write_bytes(buffer.getvalue().encode("utf-8"))
        print(f"{LEDGER} を更新した（{len(changed)}行）")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="差分があれば exit 1")
    parser.add_argument("--report", action="store_true", help="内訳と変更カードを表示するだけ")
    args = parser.parse_args(argv)
    return sync(check=args.check, report_only=args.report)


if __name__ == "__main__":
    raise SystemExit(main())
