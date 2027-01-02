#!/usr/bin/env python3
"""台帳と仕様JSONの implementation_status をコードの実態から機械的に同期する。

旧静的診断（実行済み検証の証明ではない）:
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
変える。受入済み状態は静的診断による新規昇格と区別して扱う
（マージ後の ledger-sync ワークフローが同期PRを出す）。

書込みポリシーは静的診断より保守的にする。名前だけの所有テストや
Rustソースの正規表現解析は実際の配布・テスト成功・印刷効果の証明ではない。
新規実装の自動昇格は in_progress まで。既存の両記録の合意・ソース証拠を
維持し、in_progress と未解決仕様を尊重する。tested/implemented の新しい
受入は実行した exact head のテスト・実配布・カード効果の検証に基づく
別の受入操作が必要。

Usage::

    python3 scripts/sync_card_ledger.py            # 台帳と仕様JSONを書き換える
    python3 scripts/sync_card_ledger.py --check    # 差分があれば exit 1
    python3 scripts/sync_card_ledger.py --report   # 内訳だけ表示する
"""
from __future__ import annotations

import argparse
import csv
import hashlib
import io
import json
import re
import subprocess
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
TEST_STATUS_FIELDS = ("web_test_status", "simulator_test_status")
TEST_STATUSES = frozenset({"not_run", "passed", "failed", "not_applicable"})
SPEC_TEST_STATUS_RE = {
    field: re.compile(r'("%s"\s*:\s*")([a-z_]+)(")' % field)
    for field in TEST_STATUS_FIELDS
}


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


# These are acceptance records, not a second parser of registry.rs.  In
# particular, a static match cannot prove a card is in the runtime deal pool
# (conditional exclusions, registry variants and effect reachability differ).
# Leave derive_status() as the legacy diagnostic used by existing audits.
_STATUS_RANK = {"not_started": 0, "in_progress": 1, "implemented": 2, "tested": 3}

# An explicitly reviewed hold is an acceptance constraint, not evidence
# inferred from arbitrary source text. Removing one requires review of the
# named protected test contract; do not change that test through sync.
_STATUS_CONTRACT_HOLDS = {
    "C137": ("tested", "src/cards/per_card/c137.rs"),
}


def preserve_status_contract(
    card_id: str, ledger_status: str, spec_status: str,
    derived: str, reason: str,
) -> tuple[str, str]:
    """Keep a protected status contract without weakening either source."""
    hold = _STATUS_CONTRACT_HOLDS.get(card_id)
    if hold is None:
        return derived, reason
    expected, evidence = hold
    if ledger_status != expected or spec_status != expected:
        raise ValueError(
            f"protected status contract differs from {expected}: {evidence}; "
            "review explicitly before syncing"
        )
    if derived != expected:
        return expected, "protected_status_contract"
    return derived, reason



def accepted_sync_status(
    ledger_status: str,
    spec_status: str,
    review: dict,
    *,
    source_defined: bool,
    has_definition: bool,
    owning_test: bool,
) -> tuple[str, str]:
    """Return the safe write target and its evidence/hold reason.

    No source-only evidence can promote a new card beyond in_progress.
    Agreement at a higher status is a historical acceptance, not a new
    verification; preserve it only while its minimal source evidence exists.
    Explicit unresolved specifications/held records must win over names.
    """
    if ledger_status not in _STATUS_RANK or spec_status not in _STATUS_RANK:
        raise ValueError("unknown implementation_status")
    if not source_defined:
        if has_definition:
            # Two source scanners disagree. Preserve a common historical
            # claim (or the lower existing claim) and report, never invent
            # a new acceptance or silently demote on an uncertain parse.
            return min((ledger_status, spec_status), key=_STATUS_RANK.__getitem__), "definition_scanners_disagree"
        return "not_started", "source_evidence_missing"
    if "in_progress" in (ledger_status, spec_status):
        return "in_progress", "explicit_hold"
    # A split record cannot act as an acceptance of the stronger claim.
    accepted = min((ledger_status, spec_status), key=_STATUS_RANK.__getitem__)
    unresolved = bool(review.get("unresolved_fields")) or review.get("status") == "needs_resolution"
    # Existing agreeing acceptance is historical, not newly certified.  Do
    # not silently invalidate it on the basis of source parsing or a stale
    # specification; instead expose the dispute for actual examination.
    if ledger_status == spec_status and accepted in ("implemented", "tested"):
        if accepted == "tested" and not owning_test:
            return "implemented", "historical_owning_evidence_missing"
        if unresolved or not has_definition:
            return accepted, "historical_acceptance_disputed"
        return accepted, "historical_agreement_source_present"
    if not has_definition:
        return accepted, "definition_unknown"
    if unresolved:
        return "in_progress", "explicit_hold"
    if accepted == "implemented":
        # Both sources already claim at least implemented; no new stronger
        # claim is created by resolving their mismatch to the lower one.
        return "implemented", "historical_lower_claim"
    return "in_progress", "runtime_and_executed_test_evidence_unknown"


def acceptance_self_test() -> None:
    def status(current, spec, review=None, *, defined=True, card=True, test=True):
        return accepted_sync_status(
            current, spec, review or {}, source_defined=defined,
            has_definition=card, owning_test=test,
        )[0]
    # All three legacy evidence shapes may be false positives: do not auto-test.
    assert status("not_started", "not_started") == "in_progress"
    assert status("implemented", "implemented") == "implemented"
    assert status("in_progress", "tested") == "in_progress"
    assert status("not_started", "tested") == "in_progress"
    assert status("tested", "tested") == "tested"
    assert status("tested", "tested", test=False) == "implemented"
    assert status("tested", "tested", {"status": "needs_resolution"}) == "tested"
    assert accepted_sync_status(
        "tested", "tested", {"status": "needs_resolution"},
        source_defined=True, has_definition=True, owning_test=True,
    )[1] == "historical_acceptance_disputed"
    assert status("not_started", "not_started", {"unresolved_fields": ["engine"]}) == "in_progress"
    assert status("tested", "tested", card=False) == "tested"
    assert status("tested", "tested", defined=False, card=True) == "tested"
    assert status("not_started", "not_started", card=False) == "not_started"
    assert status("not_started", "not_started", defined=False, card=True) == "not_started"
    assert status("tested", "tested", defined=False, card=False) == "not_started"
    try:
        status("unknown", "tested")
    except ValueError:
        pass
    else:
        raise AssertionError("invalid input must not be written")
    # Across every source/record combination, no tested promotion is possible
    # without a pre-existing tested claim on both sides.
    from itertools import product

    for ledger, spec, defined, card, test, review in product(
        _STATUS_RANK, _STATUS_RANK, (False, True), (False, True), (False, True),
        ({}, {"status": "needs_resolution"}, {"unresolved_fields": ["engine"]}),
    ):
        result = status(ledger, spec, review, defined=defined, card=card, test=test)
        assert result != "tested" or ledger == spec == "tested"
        if "in_progress" in (ledger, spec):
            assert result in ("not_started", "in_progress")


def status_only_csv(before: bytes, after: bytes) -> bool:
    def contents(raw: bytes):
        reader = csv.DictReader(io.StringIO(raw.decode("utf-8"), newline=""))
        rows = list(reader)
        columns = list(reader.fieldnames or [])
        if len(columns) != len(set(columns)) or not {"card_id", "implementation_status"} <= set(columns):
            raise ValueError("invalid ledger header")
        if any(None in row or None in row.values() for row in rows):
            raise ValueError("invalid ledger row")
        ids = [row["card_id"] for row in rows]
        if len(ids) != len(set(ids)):
            raise ValueError("duplicate ledger IDs")
        status_columns = ["implementation_status"] + [
            field for field in TEST_STATUS_FIELDS if field in columns
        ]
        statuses: dict[str, list[str]] = {}
        for field in status_columns:
            values = [row.pop(field) for row in rows]
            allowed = _STATUS_RANK if field == "implementation_status" else TEST_STATUSES
            if any(value not in allowed for value in values):
                raise ValueError(f"invalid ledger {field}")
            statuses[field] = values
        return columns, rows, statuses

    left_columns, left_rows, left_statuses = contents(before)
    right_columns, right_rows, right_statuses = contents(after)
    return (
        left_columns == right_columns
        and left_rows == right_rows
        and left_statuses != right_statuses
    )


def status_only_spec(before: bytes, after: bytes) -> bool:
    def contents(raw: bytes):
        text = raw.decode("utf-8")
        spec = json.loads(text)
        statuses: dict[str, str] = {}
        for field in ("implementation_status",) + TEST_STATUS_FIELDS:
            if field not in spec["review"]:
                if field != "implementation_status":
                    continue
                raise ValueError(f"invalid spec {field}")
            pattern = SPEC_STATUS_RE if field == "implementation_status" else SPEC_TEST_STATUS_RE[field]
            hits = pattern.findall(text)
            status = spec["review"][field]
            allowed = _STATUS_RANK if field == "implementation_status" else TEST_STATUSES
            if status not in allowed or len(hits) != 1 or hits[0][1] != status:
                raise ValueError(f"invalid spec {field}")
            statuses[field] = status
            # Existing generator preserves all spec formatting and other fields.
            text = pattern.sub(lambda m: f"{m.group(1)}STATUS{m.group(3)}", text, count=1)
        return text, statuses

    old, old_statuses = contents(before)
    new, new_statuses = contents(after)
    return old == new and old_statuses != new_statuses


def verify_generated_commit(commit_sha: str) -> None:
    """Prove an old sync commit contains only a status update, before replacing it."""
    if not re.fullmatch(r"[0-9a-f]{40}", commit_sha):
        raise ValueError("expected exact 40-character commit SHA")

    def git(*args: str) -> bytes:
        return subprocess.check_output(["git", *args], cwd=ROOT)

    parents = git("show", "-s", "--format=%P", commit_sha).decode().split()
    if len(parents) != 1:
        raise ValueError("sync commit must have exactly one parent")
    parent = parents[0]
    names = git("diff", "--name-status", "--no-renames", parent, commit_sha).decode().splitlines()
    if not names:
        raise ValueError("sync commit has no generated changes")
    for line in names:
        change, path = line.split("\t", 1)
        if change != "M":
            raise ValueError("sync commit adds, removes or renames a file")
        if path == "data/bga-card-base-ledger.csv":
            verifier = status_only_csv
        elif re.fullmatch(r"data/bga-card-specs/[A-E][0-9]{3}\.json", path):
            verifier = status_only_spec
        else:
            raise ValueError("sync commit changed an unrelated path")
        if not verifier(git("show", f"{parent}:{path}"), git("show", f"{commit_sha}:{path}")):
            raise ValueError(f"sync commit changes non-status content: {path}")


def generated_commit_self_test() -> None:
    csv_before = b"card_id,implementation_status,name\nA001,not_started,foo\n"
    csv_after = b"card_id,implementation_status,name\nA001,in_progress,foo\n"
    assert status_only_csv(csv_before, csv_after)
    assert not status_only_csv(csv_before, csv_after.replace(b"foo", b"bar"))
    assert not status_only_csv(csv_before, csv_before)
    spec_before = b'{"review":{"implementation_status":"not_started","status":"bga_checked"}}'
    spec_after = spec_before.replace(b"not_started", b"in_progress")
    assert status_only_spec(spec_before, spec_after)
    assert not status_only_spec(spec_before, spec_after.replace(b"bga_checked", b"needs_resolution"))
    assert not status_only_spec(spec_before, spec_before)


_LEGACY_PR_HEADER = (
    "台帳（data/bga-card-base-ledger.csv）の implementation_status を、main のコード実態"
    "（定義・登録・配線・シナリオテスト証拠）から機械同期したPRです。生成は scripts/sync_card_ledger.py、"
    "起動は .github/workflows/ledger-sync.yml です。"
)
_SYNC_PR_HEADER = (
    "台帳（data/bga-card-base-ledger.csv）の implementation_status を保守的な受入ポリシーで"
    "同期したPRです。生成は scripts/sync_card_ledger.py、起動は .github/workflows/ledger-sync.yml です。"
)
_PR_EVIDENCE_LINE = (
    "Static diagnosis only. New tested claims require an independently checked actual runtime/test "
    "result at its exact accepted source head."
)
_PR_REPORT_LINE = re.compile(
    r"(?:定義あり \d+ / 登録済み \d+ / 配布可能 \d+"
    r"|静的診断: 定義あり \d+ / 登録候補 \d+ / 配布候補 \d+（runtime未確認）"
    r"|受入要確認: \d+件（静的診断はtested昇格の証拠にしない）"
    r"|  要確認 [A-E][0-9]{3}: static=[a-z_]+ reason=[a-z_]+"
    r"|同期後の状態: (?:[a-z_]+ \d+)(?:, [a-z_]+ \d+)*"
    r"|台帳の遷移:|  [a-z_]+ -> [a-z_]+: \d+"
    r"|台帳の遷移なし（台帳は実態と一致）"
    r"|仕様JSONの更新: \d+件"
    r"|/home/runner/work/agricola-re-ai/agricola-re-ai/data/bga-card-base-ledger\.csv を更新した（\d+行）"
    r"|仕様JSONを更新した（\d+件）)"
)


def generated_pr_body_is_safe(text: str) -> bool:
    """Only regenerate a known machine-owned body, never free-form notes.

    Checksum-tagged bodies detect incidental edits; the checksum is not authentication.
    Older body formats have no digest; accept their exact header/metadata and
    restrictive emitted report grammar, not arbitrary prose or attachments.
    """
    core = text.rstrip("\n")
    signature = re.search(r"\n\n<!-- ledger-sync generated sha256=([0-9a-f]{64}) -->\Z", core)
    if signature is not None:
        payload = core[:signature.start()]
        return (
            payload.startswith(_SYNC_PR_HEADER + "\n\n")
            and hashlib.sha256(payload.encode("utf-8")).hexdigest() == signature.group(1)
        )

    lines = core.split("\n")
    if not lines or lines[0] != _LEGACY_PR_HEADER:
        return False
    if len(lines) >= 5 and lines[1:3] == ["", "```"] and lines[-1] == "```":
        report = lines[3:-1]
    elif (
        len(lines) >= 9
        and lines[1] == ""
        and re.fullmatch(r"Source main: [0-9a-f]{40}", lines[2])
        and re.fullmatch(r"Generated PR head: [0-9a-f]{40}", lines[3])
        and lines[4:7] == [_PR_EVIDENCE_LINE, "", "~~~"]
        and lines[-1] == "~~~"
    ):
        report = lines[7:-1]
    else:
        return False
    return (
        bool(report)
        and any(line.startswith("同期後の状態: ") for line in report)
        and any(line.startswith("仕様JSONの更新: ") for line in report)
        and all(_PR_REPORT_LINE.fullmatch(line) for line in report)
    )


def generated_pr_body_has_head(text: str, expected_sha: str) -> bool:
    return (
        generated_pr_body_is_safe(text)
        and re.fullmatch(r"[0-9a-f]{40}", expected_sha) is not None
        and re.findall(r"^Generated PR head: ([0-9a-f]{40})$", text, re.MULTILINE) == [expected_sha]
    )


def sign_generated_pr_body(path: Path) -> None:
    core = path.read_text(encoding="utf-8").rstrip("\n")
    digest = hashlib.sha256(core.encode("utf-8")).hexdigest()
    path.write_text(core + f"\n\n<!-- ledger-sync generated sha256={digest} -->\n", encoding="utf-8")


def generated_pr_body_self_test() -> None:
    old = _LEGACY_PR_HEADER + "\n\n```\n定義あり 725 / 登録済み 713 / 配布可能 707\n同期後の状態: tested 691\n仕様JSONの更新: 123件\n```"
    assert generated_pr_body_is_safe(old)
    assert not generated_pr_body_is_safe(old + "\n\nmanual note")
    assert not generated_pr_body_is_safe(old.replace("tested 691", "tested 691; manual"))
    signed = _SYNC_PR_HEADER + "\n\nnew generated content"
    digest = hashlib.sha256(signed.encode()).hexdigest()
    signed += f"\n\n<!-- ledger-sync generated sha256={digest} -->"
    assert generated_pr_body_is_safe(signed)
    assert not generated_pr_body_is_safe(signed.replace("new generated", "manual"))
    assert not generated_pr_body_has_head(old, "a" * 40)
    with_head = _SYNC_PR_HEADER + "\n\nGenerated PR head: " + "a" * 40
    with_head += f"\n\n<!-- ledger-sync generated sha256={hashlib.sha256(with_head.encode()).hexdigest()} -->"
    assert generated_pr_body_has_head(with_head, "a" * 40)
    assert not generated_pr_body_has_head(with_head, "b" * 40)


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


def parse_card_scope(values: list[str] | None) -> tuple[str, ...] | None:
    if values is None:
        return None
    tokens: list[str] = []
    for value in values:
        for part in value.split(","):
            token = part.strip()
            if not token:
                raise ValueError("empty card id")
            tokens.append(token)
    if not tokens:
        raise ValueError("at least one card id is required")
    duplicates = sorted(card for card, count in Counter(tokens).items() if count > 1)
    if duplicates:
        raise ValueError(f"duplicate card id(s): {', '.join(duplicates)}")
    return tuple(tokens)


def sync(
    *,
    check: bool,
    report_only: bool,
    cards: tuple[str, ...] | None = None,
    json_output: bool = False,
) -> int:
    if json_output and not report_only:
        print("--json requires --report", file=sys.stderr)
        return 2
    emit = (lambda *args, **kwargs: None) if json_output else print
    if cards is not None:
        if not cards:
            print("--cards: at least one card id is required", file=sys.stderr)
            return 2
        duplicates = sorted(card for card, count in Counter(cards).items() if count > 1)
        if duplicates:
            print(f"--cards: duplicate card id(s): {', '.join(duplicates)}", file=sys.stderr)
            return 2
    sources = collect_sources()
    definitions, _registry = index_cards(sources)
    by_card: dict[str, list[dict]] = {}
    for definition in definitions:
        by_card.setdefault(definition["card_id"], []).append(definition)

    rule = parse_unwired_rule(REGISTRY_RS.read_text(encoding="utf-8"))
    # Passive は規則名（HardworkingManPersonalSpace）で判定する。汎用変種に
    # 入れると Passive 効果を持つ全カードが配線なしになる。
    rule = (rule[0], rule[1] - {"Passive"}, rule[2], rule[3])
    index = SourceIndex()
    evidence = set(index.tested)

    fieldnames, rows, newline = load_ledger()
    if "implementation_status" not in fieldnames:
        print("ledger has no implementation_status column", file=sys.stderr)
        return 2
    present_test_fields = [field for field in TEST_STATUS_FIELDS if field in fieldnames]
    if present_test_fields and len(present_test_fields) != len(TEST_STATUS_FIELDS):
        print("ledger has an incomplete test status column set", file=sys.stderr)
        return 2
    has_test_status_columns = len(present_test_fields) == len(TEST_STATUS_FIELDS)
    try:
        specs = load_spec_statuses()
    except ValueError as exc:
        print(f"spec status load failed: {exc}", file=sys.stderr)
        return 2

    ids = [row.get("card_id", "") for row in rows]
    if len(set(ids)) != len(ids) or set(ids) != set(specs):
        print("ledger/spec card IDs disagree or repeat; no changes written", file=sys.stderr)
        return 2
    scope = set(cards) if cards is not None else None
    if scope is not None:
        unknown = sorted(scope - set(ids))
        if unknown:
            print(f"--cards: unknown card id(s): {', '.join(unknown)}", file=sys.stderr)
            return 2
        emit(f"スコープ: {', '.join(cards)}（スコープ外カードは判定しない）")

    transitions: Counter = Counter()
    changed: list[tuple[str, str, str]] = []
    spec_changed: list[tuple[str, str, str]] = []
    test_status_changed: list[tuple[str, str, str, str]] = []
    derived_counts: Counter = Counter()
    review_queue: list[tuple[str, str, str]] = []
    for row in rows:
        card_id = row["card_id"]
        if scope is not None and card_id not in scope:
            continue
        current = row["implementation_status"]
        spec = specs[card_id]
        try:
            review = json.loads(spec[1])["review"]
            if has_test_status_columns:
                for field in TEST_STATUS_FIELDS:
                    ledger_value = row.get(field, "")
                    if ledger_value not in TEST_STATUSES:
                        raise ValueError(f"invalid ledger {field} {ledger_value!r}")
                    spec_value = review.get(field)
                    if spec_value not in TEST_STATUSES:
                        raise ValueError(f"invalid spec {field} {spec_value!r}")
                    if spec_value != ledger_value:
                        test_status_changed.append((card_id, field, spec_value, ledger_value))
            definitions_for_card = by_card.get(card_id, [])
            diagnostic = derive_status(card_id, definitions_for_card, rule, evidence)
            derived, reason = accepted_sync_status(
                current, spec[2], review,
                source_defined=card_id in index.defined,
                has_definition=bool(definitions_for_card),
                owning_test=card_id in evidence,
            )
            derived, reason = preserve_status_contract(
                card_id, current, spec[2], derived, reason,
            )
        except (KeyError, TypeError, ValueError) as exc:
            print(f"{card_id}: acceptance evidence invalid: {exc}", file=sys.stderr)
            return 2
        if diagnostic != derived or reason in {
            "explicit_hold", "historical_acceptance_disputed",
            "historical_owning_evidence_missing",
            "runtime_and_executed_test_evidence_unknown",
            "definition_scanners_disagree", "definition_unknown",
            "protected_status_contract",
        }:
            review_queue.append((card_id, diagnostic, reason))
        derived_counts[derived] += 1
        if derived != current:
            transitions[(current, derived)] += 1
            changed.append((card_id, current, derived))
            row["implementation_status"] = derived
        if spec[2] != derived:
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
    emit(f"静的診断: 定義あり {defined} / 登録候補 {registered} / 配布候補 {dispatchable}（runtime未確認）")
    emit(f"受入要確認: {len(review_queue)}件（静的診断はtested昇格の証拠にしない）")
    for card_id, diagnostic, reason in review_queue:
        emit(f"  要確認 {card_id}: static={diagnostic} reason={reason}")
    emit("同期後の状態: " + ", ".join(f"{k} {derived_counts[k]}" for k in sorted(derived_counts)))
    if transitions:
        emit("台帳の遷移:")
        for (before, after), count in sorted(transitions.items()):
            emit(f"  {before} -> {after}: {count}")
    else:
        emit("台帳の遷移なし（台帳は実態と一致）")
    emit(f"仕様JSONの更新: {len(spec_changed)}件")

    if report_only:
        if json_output:
            payload = {
                "ledger": [
                    {"card_id": card_id, "before": before, "after": after}
                    for card_id, before, after in changed
                ],
                "spec": [
                    {"card_id": card_id, "before": before, "after": after}
                    for card_id, before, after in spec_changed
                ],
                "test_status": [
                    {"card_id": card_id, "field": field, "before": before, "after": after}
                    for card_id, field, before, after in test_status_changed
                ],
                "review_queue": len(review_queue),
            }
            print(json.dumps(payload, ensure_ascii=False))
            return 0
        for card_id, before, after in changed:
            emit(f"  台帳 {card_id}: {before} -> {after}")
        for card_id, before, after in spec_changed:
            emit(f"  仕様 {card_id}: {before} -> {after}")
        for card_id, field, before, after in test_status_changed:
            emit(f"  仕様 {field} {card_id}: {before} -> {after}")
        return 0
    if check:
        return 1 if (changed or spec_changed or test_status_changed) else 0
    if changed:
        buffer = io.StringIO()
        writer = csv.DictWriter(buffer, fieldnames=fieldnames, lineterminator=newline)
        writer.writeheader()
        writer.writerows(rows)
        LEDGER.write_bytes(buffer.getvalue().encode("utf-8"))
        emit(f"{LEDGER} を更新した（{len(changed)}行）")
    spec_updates: dict[str, str] = {}
    for card_id, _before, after in spec_changed:
        path, raw, _current = specs[card_id]
        text = raw.decode("utf-8")
        spec_updates[card_id] = SPEC_STATUS_RE.sub(
            lambda m: f"{m.group(1)}{after}{m.group(3)}", text, count=1
        )
    for card_id, field, _before, after in test_status_changed:
        path, raw, _current = specs[card_id]
        text = spec_updates.get(card_id, raw.decode("utf-8"))
        updated = SPEC_TEST_STATUS_RE[field].sub(
            lambda m: f"{m.group(1)}{after}{m.group(3)}", text, count=1
        )
        if updated == text:
            raise ValueError(f"{card_id}: spec {field} not found")
        spec_updates[card_id] = updated
    for card_id, updated in spec_updates.items():
        specs[card_id][0].write_bytes(updated.encode("utf-8"))
    if spec_changed or test_status_changed:
        emit(f"仕様JSONを更新した（{len(spec_updates)}件）")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="差分があれば exit 1")
    parser.add_argument("--report", action="store_true", help="内訳と変更カードを表示するだけ")
    parser.add_argument("--json", action="store_true", help="with --report, emit normalized diff JSON")
    parser.add_argument(
        "--cards",
        action="append",
        metavar="IDS",
        help="comma-separated card IDs to scope evaluation (fail closed on empty, duplicate, or unknown IDs)",
    )
    parser.add_argument("--self-test", action="store_true", help="保守的受入ポリシーの対照")
    parser.add_argument("--verify-generated-commit", metavar="SHA", help="既存同期commitがstatus-onlyであることを確認")
    parser.add_argument("--verify-generated-pr-body", type=Path, metavar="FILE", help="既存PR本文が生成済みで人手追記なしと確認")
    parser.add_argument("--sign-generated-pr-body", type=Path, metavar="FILE", help="新しい生成本文に内容digestを付す")
    parser.add_argument("--generated-pr-body-head", nargs=2, metavar=("FILE", "SHA"), help="生成本文が既に期待headを示すか確認")
    args = parser.parse_args(argv)
    non_sync_modes = (
        args.self_test
        or args.verify_generated_commit
        or args.verify_generated_pr_body is not None
        or args.sign_generated_pr_body is not None
        or args.generated_pr_body_head is not None
    )
    if args.cards is not None and non_sync_modes:
        parser.error("--cards can only be combined with --check, --report, or the default sync mode")
    if args.json and not args.report:
        parser.error("--json can only be combined with --report")
    if args.verify_generated_pr_body is not None:
        if not generated_pr_body_is_safe(args.verify_generated_pr_body.read_text(encoding="utf-8")):
            print("existing PR body is not a known generated body; preserve it", file=sys.stderr)
            return 2
        return 0
    if args.sign_generated_pr_body is not None:
        sign_generated_pr_body(args.sign_generated_pr_body)
        return 0
    if args.generated_pr_body_head is not None:
        path, expected_sha = args.generated_pr_body_head
        return 0 if generated_pr_body_has_head(Path(path).read_text(encoding="utf-8"), expected_sha) else 1
    if args.verify_generated_commit:
        if args.check or args.report or args.self_test:
            parser.error("--verify-generated-commit cannot be combined with sync options")
        try:
            verify_generated_commit(args.verify_generated_commit)
        except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as exc:
            print(f"generated commit verification failed: {exc}", file=sys.stderr)
            return 2
        print("generated commit status-only: OK")
        return 0
    if args.self_test:
        acceptance_self_test()
        generated_commit_self_test()
        generated_pr_body_self_test()
        print("acceptance policy self-test: OK")
        return 0
    try:
        cards = parse_card_scope(args.cards)
    except ValueError as exc:
        print(f"--cards: {exc}", file=sys.stderr)
        return 2
    try:
        return sync(
            check=args.check,
            report_only=args.report,
            cards=cards,
            json_output=args.json,
        )
    except Exception as exc:
        print(f"ledger sync failed: {type(exc).__name__}: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
