#!/usr/bin/env python3
"""Check that Web decision types and pending payload types are wired.

This script runs five static, deterministic checks:
1. Every pending view "type" emitted by the Web layer has a branch in
   web/index.html. Otherwise the stock Web UI stops with
   "現在のWeb操作ではこの選択を扱えません".
2. Every JSON "type" literal used by pending/engine source files is mentioned
   in the Web layer (src/web.rs / src/web/*.rs) or explicitly allowlisted.
   A card-prefixed decision type (`^[a-z][0-9]{3}_<payload>`, e.g.
   `c138_day_laborer_choice` for the payload `day_laborer_choice`) counts as
   the payload reference.
3. Every PendingKind enum variant has a lexical code reference in the Web
   layer or is explicitly allowlisted. This is not a semantic render/submit proof.
4. Every variant of Custom inner op enums (currently ReturningHomeOp) is
   lexically referenced by the Web layer or explicitly allowlisted.
5. No allowlist entry is already satisfied by the Web layer. A satisfied entry
   is dead weight: it makes the unresolved list claim that finished work is
   still missing, so remove the entry in the PR that wires the path.
"""
from __future__ import annotations

import argparse
import re
import sys
from pathlib import Path

VIEW_SOURCES = (
    "src/web.rs",
    "src/paper_knife.rs",
    "src/returning_home.rs",
)
VIEW_SOURCE_GLOBS = ("src/web/*.rs",)
SKIP_SOURCES = {"src/web/tests.rs"}
UNSUPPORTED_TYPE = "unsupported"
UNHANDLED_ALLOWLIST = {
    "plow_fields": "existing unhandled view (PaidPlow uses paid_plow/additional_plow)",
    "spend_resource": "existing unhandled view (shared with C057 etc.)",
}
UNHANDLED_PENDING_ALLOWLIST = {
    "a092_adopt_newborn": "existing custom pending without a Web view",
    "a159_joiner_of_the_sea": "existing custom pending without a Web view",
    "after_improvement_pay_printed_cost_building_resource": "existing custom pending without a Web view",
    "after_improvement_printed_cost_gain": "existing custom pending without a Web view",
    "after_worker_optional_take_building_resource": "existing custom pending without a Web view",
    "after_worker_optional_take_other_accumulation": "existing custom pending without a Web view",
    "bake_bread_optional_exchange": "existing pending context without a Web view",
    "before_work_phase_placement": "existing pending context without a Web view",
    "boar_spear_convert": "existing custom pending without a Web view",
    "c022_move_first_person": "C022 payload type; Web view c022_first_person is wired in src/web.rs and web/index.html",
    "buy_building_resource": "existing custom pending without a Web view",
    "d159_reed_seller": "existing custom pending without a Web view",
    "e106_emergency_seller": "existing custom pending without a Web view",
    "e166_roastmaster": "existing custom pending without a Web view",
    "full_peasant_followup": "existing custom pending without a Web view",
    "harvest_decision_window": "existing pending context without a Web view",
    "harvest_field_optional_exchange": "existing custom pending without a Web view",
    "item": "E030 card effect JSON, not a pending decision payload",
    "junior_artist_followup": "existing custom pending without a Web view",
    "night_school_fireplace": "handled through returning_home helper (ConstructionOffer) without a literal in the Web layer",
    "night_school_site_manager": "handled through returning_home helper (ConstructionOffer) without a literal in the Web layer",
    "one_of": "E030 card effect JSON, not a pending decision payload",
    "optional_family_growth_after_room": "existing custom pending without a Web view",
}
PENDING_KIND_ALLOWLIST = {
    "ReserveStablesOnActionSpaces": "E148: existing pending kind without a Web view",
    "PlaceTriggeredReservedStable": "E148: existing pending kind without a Web view",
    "ChoosePayment": "existing pending kind without a Web view",
    "DelayedWellRelief": "existing pending kind without a Web view",
    "Renovate": "existing pending kind without a Web view",
    "BeforeBakeBreadOptionalExchange": "existing pending kind without a Web view",
    "AfterBakeBreadOptionalExchange": "existing pending kind without a Web view",
    "RenovationPayment": "existing pending kind without a Web view",
    "ChooseAnimalDouble": "existing pending kind without a Web view",
    "SowOneField": "existing pending kind without a Web view",
    "ReturnStables": "existing pending kind without a Web view",
    "AfterWorkerPlaceStoneBuildFences": "existing pending kind without a Web view",
    "AfterImprovementPrintedCostGain": "existing pending kind without a Web view",
    "BeforeWorkPhaseWorkerPlacement": "existing pending kind without a Web view",
    "AfterWorkerBuildPastureFromGainedWood": "existing pending kind without a Web view",
    "AfterTurnRetrainingSwapOffer": "existing pending kind without a Web view",
    "AfterWorkerPlaceWoodPlayOccupation": "existing pending kind without a Web view",
    "AfterCraftImprovementPlayOccupation": "existing pending kind without a Web view",
    "AfterWoodDepositThresholdExchange": "existing pending kind without a Web view",
    "WorkPhaseEndOptionalAction": "existing pending kind without a Web view",
    "DiscountedImprovementAction": "E130: existing pending kind without a Web view",
}
RETURNING_HOME_OP_ALLOWLIST = {}
CUSTOM_OP_ENUMS = (
    ("src/returning_home.rs", "ReturningHomeOp"),
)
PENDING_KIND_REF_RE = re.compile(r"\bPendingKind\s*::\s*([A-Za-z0-9_]+)")
RUST_RAW_STRING_RE = re.compile(r'(?:br|cr|r)(#*)"')
RUST_CHAR_RE = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|[^\n])|[^'\\\n])'")
EMITTED_TYPE_RE = re.compile(r'"type"\s*:\s*"([a-z0-9_]+)"')
DYNAMIC_PLOW_TYPE_RE = re.compile(r'\(\s*"([a-z0-9_]+)"\s*,\s*"[A-Z]\d{3}"')
CLIENT_TYPE_RE = re.compile(r'decision\??\.type\s*[!=]==?\s*"([a-z0-9_]+)"')
STRING_LITERAL_RE = re.compile(r'"([a-z0-9_]+)"')
CARD_PREFIXED_TYPE_RE = re.compile(r"^[a-z][0-9]{3}_")


def view_sources(root: Path) -> list[Path]:
    paths = [root / name for name in VIEW_SOURCES]
    for pattern in VIEW_SOURCE_GLOBS:
        paths.extend(sorted(root.glob(pattern)))
    return [path for path in paths if path.is_file() and str(path.relative_to(root)).replace("\\", "/") not in SKIP_SOURCES]


def web_layer_sources(root: Path) -> list[Path]:
    paths = [root / "src/web.rs"]
    paths.extend(sorted(root.glob("src/web/*.rs")))
    return [path for path in paths if path.is_file() and path.relative_to(root).as_posix() != "src/web/tests.rs"]


def emitted_decision_types(root: Path) -> dict[str, str]:
    types: dict[str, str] = {}
    for path in view_sources(root):
        rel = path.relative_to(root).as_posix()
        text = path.read_text(encoding="utf-8")
        for match in EMITTED_TYPE_RE.finditer(text):
            name = match.group(1)
            if name == UNSUPPORTED_TYPE:
                continue
            line = text.count("\n", 0, match.start()) + 1
            types.setdefault(name, f"{rel}:{line}")
        if rel == "src/web/paid_plow.rs":
            for match in DYNAMIC_PLOW_TYPE_RE.finditer(text):
                line = text.count("\n", 0, match.start()) + 1
                types.setdefault(match.group(1), f"{rel}:{line}")
    return types


def handled_decision_types(root: Path) -> set[str]:
    html = (root / "web/index.html").read_text(encoding="utf-8")
    return set(CLIENT_TYPE_RE.findall(html))


def check(root: Path) -> list[tuple[str, str]]:
    handled = handled_decision_types(root)
    return [
        (name, location)
        for name, location in sorted(emitted_decision_types(root).items())
        if name not in handled and name not in UNHANDLED_ALLOWLIST
    ]


def pending_payload_types(root: Path) -> dict[str, str]:
    types: dict[str, str] = {}
    for path in sorted(root.glob("src/**/*.rs")):
        rel = path.relative_to(root).as_posix()
        if "test" in rel:
            continue
        text = path.read_text(encoding="utf-8")
        for match in EMITTED_TYPE_RE.finditer(text):
            name = match.group(1)
            if name == UNSUPPORTED_TYPE:
                continue
            line = text.count("\n", 0, match.start()) + 1
            types.setdefault(name, f"{rel}:{line}")
    return types


def web_presentation_literals(root: Path) -> set[str]:
    literals: set[str] = set()
    for path in web_layer_sources(root):
        literals.update(STRING_LITERAL_RE.findall(path.read_text(encoding="utf-8")))
    return literals


def payload_reference_matches(name: str, literals: set[str]) -> bool:
    """Whether the Web layer already names a pending payload type.

    The Web layer often exposes a payload through a card-prefixed decision type
    instead of the raw payload literal: the C138 payload `day_laborer_choice`
    is presented as `c138_day_laborer_choice` (`src/web/decisions.rs`). Treat a
    card-prefixed decision type (`^[a-z][0-9]{3}_<payload>`) as a reference so
    the payload does not stay allowlisted forever. A merely longer name
    (`bake_bread_optional_exchange` for `optional_exchange`) is not a reference.
    """
    suffix = "_" + name
    return any(
        literal == name
        or (literal.endswith(suffix) and CARD_PREFIXED_TYPE_RE.match(literal))
        for literal in literals
    )


def referenced_pending_payload_types(root: Path) -> set[str]:
    literals = web_presentation_literals(root)
    return {
        name
        for name in pending_payload_types(root)
        if payload_reference_matches(name, literals)
    }


def check_pending_payload_types(root: Path) -> list[tuple[str, str]]:
    referenced = referenced_pending_payload_types(root)
    return [
        (name, location)
        for name, location in sorted(pending_payload_types(root).items())
        if name not in referenced and name not in UNHANDLED_PENDING_ALLOWLIST
    ]


def rust_code_mask(text: str) -> str:
    """Mask comments and literals, preserving character offsets and line breaks.

    This is a lexical reference check, not a semantic Rust/Web parser.
    """
    masked = list(text)
    i = 0
    while i < len(text):
        end = None
        if text.startswith("//", i):
            end = text.find("\n", i)
            if end < 0:
                end = len(text)
        elif text.startswith("/*", i):
            depth = 1
            end = i + 2
            while end < len(text) and depth:
                if text.startswith("/*", end):
                    depth += 1
                    end += 2
                elif text.startswith("*/", end):
                    depth -= 1
                    end += 2
                else:
                    end += 1
            if depth:
                raise ValueError("unterminated Rust block comment")
        elif text[i] in "rbc" and (
            i == 0 or not (text[i - 1].isalnum() or text[i - 1] == "_")
        ):
            raw = RUST_RAW_STRING_RE.match(text, i)
            if raw:
                close = '"' + raw.group(1)
                end = text.find(close, raw.end())
                if end < 0:
                    raise ValueError("unterminated Rust raw string")
                end += len(close)
        elif text[i] == '"':
            end = i + 1
            while end < len(text) and text[end] != '"':
                end += 2 if text[end] == "\\" else 1
            if end >= len(text):
                raise ValueError("unterminated Rust string")
            end += 1
        elif text[i] == "'":
            # A lifetime/label is not a quoted character.
            char = RUST_CHAR_RE.match(text, i)
            if char:
                end = char.end()
        if end is None:
            i += 1
        else:
            for pos in range(i, end):
                if text[pos] not in "\r\n":
                    masked[pos] = " "
            i = end
    return "".join(masked)


def balanced_end(code: str, start: int) -> int:
    closing = {"(": ")", "[": "]", "{": "}"}
    stack = [closing[code[start]]]
    for i in range(start + 1, len(code)):
        ch = code[i]
        if ch in closing:
            stack.append(closing[ch])
        elif ch in ")]}":
            if ch != stack.pop():
                raise ValueError("mismatched delimiter in checked enum")
            if not stack:
                return i + 1
    raise ValueError("unclosed delimiter in checked enum")


def skip_space(code: str, pos: int) -> int:
    while pos < len(code) and code[pos].isspace():
        pos += 1
    return pos


def enum_variants(root: Path, rel: str, enum_name: str) -> dict[str, str]:
    path = root / rel
    if not path.is_file():
        raise ValueError(f"{rel} is missing")
    text = path.read_text(encoding="utf-8")
    code = rust_code_mask(text)
    pattern = re.compile(rf"\bpub\s+enum\s+{re.escape(enum_name)}\s*\{{")
    matches = list(pattern.finditer(code))
    if len(matches) != 1:
        raise ValueError(f"expected exactly one {enum_name} enum")
    start = matches[0].end()
    end = balanced_end(code, start - 1) - 1
    variants: dict[str, str] = {}
    pos = skip_space(code, start)
    while pos < end:
        while code[pos] == "#":
            bracket = skip_space(code, pos + 1)
            if code[bracket] != "[":
                raise ValueError(f"malformed {enum_name} variant attribute")
            pos = skip_space(code, balanced_end(code, bracket))
        variant_match = re.match(r"[A-Z][A-Za-z0-9_]*", code[pos:end])
        if not variant_match:
            raise ValueError(f"unrecognized {enum_name} variant")
        name = variant_match.group()
        if name in variants:
            raise ValueError(f"duplicate {enum_name} variant")
        line = text.count("\n", 0, pos) + 1
        variants[name] = f"{rel}:{line}"
        pos = skip_space(code, pos + len(name))
        if pos < end and code[pos] in "({":
            pos = skip_space(code, balanced_end(code, pos))
        if pos < end and code[pos] == "=":
            pos = skip_space(code, pos + 1)
            while pos < end and code[pos] != ",":
                if code[pos] in "([{":
                    pos = balanced_end(code, pos)
                else:
                    pos += 1
        if pos == end:
            break
        if pos > end or code[pos] != ",":
            raise ValueError(f"unrecognized {enum_name} variant suffix: {name}")
        pos = skip_space(code, pos + 1)
    if not variants:
        raise ValueError(f"{enum_name} enum contains no variants")
    return variants


def pending_kind_variants(root: Path) -> dict[str, str]:
    return enum_variants(root, "src/pending.rs", "PendingKind")


def pending_kind_references(root: Path) -> set[str]:
    refs: set[str] = set()
    for path in web_layer_sources(root):
        refs.update(PENDING_KIND_REF_RE.findall(rust_code_mask(path.read_text(encoding="utf-8"))))
    return refs


def check_pending_kind_variants(root: Path) -> list[tuple[str, str]]:
    refs = pending_kind_references(root)
    return [
        (name, location)
        for name, location in sorted(pending_kind_variants(root).items())
        if name not in refs and name not in PENDING_KIND_ALLOWLIST
    ]


def custom_op_references(root: Path, enum_name: str) -> set[str]:
    layer = "\n".join(
        rust_code_mask(path.read_text(encoding="utf-8")) for path in web_layer_sources(root)
    )
    return set(re.findall(rf"\b{re.escape(enum_name)}\s*::\s*([A-Za-z0-9_]+)", layer))


def check_custom_op_variants(root: Path) -> list[tuple[str, str]]:
    missing: list[tuple[str, str]] = []
    for rel, enum_name in CUSTOM_OP_ENUMS:
        refs = custom_op_references(root, enum_name)
        allowlist = RETURNING_HOME_OP_ALLOWLIST if enum_name == "ReturningHomeOp" else {}
        for name, location in sorted(enum_variants(root, rel, enum_name).items()):
            if name not in refs and name not in allowlist:
                missing.append((f"{enum_name}::{name}", location))
    return missing


def satisfied_allowlist_entries(root: Path) -> list[tuple[str, str, str]]:
    """Allowlist entries that the Web layer already satisfies.

    An allowlist entry only suppresses a "no Web reference" report. Once the
    Web layer references the decision type / pending payload / pending kind /
    custom op again, the entry is dead weight: it hides that the path is
    already playable, so the "Web 未配線" backlog keeps listing finished work
    and duplicate wiring PRs get opened. Report them so the entry is removed
    in the PR that wires the path (`tests/test_legacy_effect_coverage.py`
    keeps the same "allowlist must not rot" rule for legacy projections).
    """
    satisfied: list[tuple[str, str, str]] = []
    handled = handled_decision_types(root)
    for name in sorted(UNHANDLED_ALLOWLIST):
        if name in handled:
            satisfied.append(
                (
                    "UNHANDLED_ALLOWLIST",
                    name,
                    "web/index.html already renders and answers this decision type",
                )
            )
    referenced_payloads = referenced_pending_payload_types(root)
    for name in sorted(UNHANDLED_PENDING_ALLOWLIST):
        if name in referenced_payloads:
            satisfied.append(
                (
                    "UNHANDLED_PENDING_ALLOWLIST",
                    name,
                    "the Web layer already references this pending payload type",
                )
            )
    kind_refs = pending_kind_references(root)
    for name in sorted(PENDING_KIND_ALLOWLIST):
        if name in kind_refs:
            satisfied.append(
                (
                    "PENDING_KIND_ALLOWLIST",
                    name,
                    "the Web layer already references this PendingKind variant",
                )
            )
    op_refs = custom_op_references(root, "ReturningHomeOp")
    for name in sorted(RETURNING_HOME_OP_ALLOWLIST):
        if name in op_refs:
            satisfied.append(
                (
                    "RETURNING_HOME_OP_ALLOWLIST",
                    name,
                    f"the Web layer already references ReturningHomeOp::{name}",
                )
            )
    return satisfied


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args(argv)
    missing = check(args.root)
    pending_missing = check_pending_payload_types(args.root)
    try:
        kind_missing = check_pending_kind_variants(args.root)
        op_missing = check_custom_op_variants(args.root)
    except (ValueError, OSError) as error:
        print(f"Cannot verify pending enum references: {error}", file=sys.stderr)
        return 1
    satisfied = satisfied_allowlist_entries(args.root)
    if missing or pending_missing or kind_missing or op_missing or satisfied:
        if missing:
            print("Web decision types emitted by the server without a web/index.html handler:", file=sys.stderr)
            for name, location in missing:
                print(f"  - {name} ({location})", file=sys.stderr)
            print(
                "Add a render/submit branch for each type in web/index.html, or add it to UNHANDLED_ALLOWLIST in this script with the unresolved spec record.",
                file=sys.stderr,
            )
        if pending_missing:
            print("Pending payload types without a Web presentation reference:", file=sys.stderr)
            for name, location in pending_missing:
                print(f"  - {name} ({location})", file=sys.stderr)
            print(
                "Add a Web view/resolution path, or add the type to UNHANDLED_PENDING_ALLOWLIST in this script with the unresolved spec record.",
                file=sys.stderr,
            )
        if kind_missing:
            print("PendingKind variants without a Web presentation reference:", file=sys.stderr)
            for name, location in kind_missing:
                print(f"  - {name} ({location})", file=sys.stderr)
            print(
                "Add a Web view/resolution path, or add the variant to PENDING_KIND_ALLOWLIST in this script with the unresolved spec record.",
                file=sys.stderr,
            )
        if op_missing:
            print("Custom inner op variants without a Web layer reference:", file=sys.stderr)
            for name, location in op_missing:
                print(f"  - {name} ({location})", file=sys.stderr)
            print(
                "Add a Web view/resolution path, or add the variant to RETURNING_HOME_OP_ALLOWLIST in this script with the unresolved spec record.",
                file=sys.stderr,
            )
        if satisfied:
            print(
                "Allowlist entries the Web layer already satisfies:",
                file=sys.stderr,
            )
            for allowlist, name, reason in satisfied:
                print(f"  - {allowlist}::{name}: {reason}", file=sys.stderr)
            print(
                "Remove these entries from the allowlist: the wiring already exists, so keeping the entry makes the unresolved list claim finished work is still missing.",
                file=sys.stderr,
            )
        return 1
    print("Web decision type wiring: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
