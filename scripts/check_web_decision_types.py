#!/usr/bin/env python3
"""Check that Web decision types and pending payload types are wired.

This script runs three static, deterministic checks:
1. Every pending view "type" emitted by the Web layer has a branch in
   web/index.html. Otherwise the stock Web UI stops with
   "現在のWeb操作ではこの選択を扱えません".
2. Every JSON "type" literal used by pending/engine source files is mentioned
   in the Web presentation layer or explicitly allowlisted. Otherwise a new
   PendingKind::Custom payload type falls through to "unsupported" without any
   Web view.
3. Each PendingKind enum variant has a lexical code reference in the Web
   presentation sources or a recorded allowlist entry. This does not prove
   an actual UI render/submit path.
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
    "apiary_sow": "existing unhandled view",
    "e097_beneficiary_play": "E097: recorded in spec unresolved_fields",
    "plow_fields": "existing unhandled view (PaidPlow uses paid_plow/additional_plow)",
    "return_stable_for_minor": "D102: existing unhandled view",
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
    "buy_building_resource": "existing custom pending without a Web view",
    "d093_return_placed_person_home": "existing custom pending without a Web view",
    "d159_reed_seller": "existing custom pending without a Web view",
    "day_laborer_choice": "existing custom pending without a Web view",
    "e166_roastmaster": "existing custom pending without a Web view",
    "e167_dairy_crier": "existing custom pending without a Web view",
    "full_peasant_followup": "existing custom pending without a Web view",
    "harvest_decision_window": "existing pending context without a Web view",
    "harvest_field_optional_exchange": "existing custom pending without a Web view",
    "item": "E030 card effect JSON, not a pending decision payload",
    "junior_artist_followup": "existing custom pending without a Web view",
    "one_of": "E030 card effect JSON, not a pending decision payload",
    "optional_family_growth_after_room": "existing custom pending without a Web view",
}
PENDING_KIND_ALLOWLIST = {
    "ReserveStablesOnActionSpaces": "E148: existing pending kind without a Web view",
    "PlaceTriggeredReservedStable": "E148: existing pending kind without a Web view",
    "ChoosePayment": "existing pending kind without a Web view",
    "DelayedWellRelief": "existing pending kind without a Web view",
    "ChooseAnimalPlacement": "existing pending kind without a Web view",
    "BuildStable": "existing pending kind without a Web view",
    "Renovate": "existing pending kind without a Web view",
    "BeforeBakeBreadOptionalExchange": "existing pending kind without a Web view",
    "AfterBakeBreadOptionalExchange": "existing pending kind without a Web view",
    "RenovationPayment": "existing pending kind without a Web view",
    "ChooseAnimalDouble": "existing pending kind without a Web view",
    "SowOneField": "existing pending kind without a Web view",
    "ReturnStables": "existing pending kind without a Web view",
    "AfterWorkerPlaceStoneBuildFences": "existing pending kind without a Web view",
    "AfterWorkerBuildFencesReplacement": "existing pending kind without a Web view",
    "AfterImprovementPrintedCostGain": "existing pending kind without a Web view",
    "BeforeWorkPhaseWorkerPlacement": "existing pending kind without a Web view",
    "AfterWorkerBuildPastureFromGainedWood": "existing pending kind without a Web view",
    "AfterTurnRetrainingSwapOffer": "existing pending kind without a Web view",
    "AfterWorkerPlaceWoodPlayOccupation": "existing pending kind without a Web view",
    "AfterCraftImprovementPlayOccupation": "existing pending kind without a Web view",
    "AfterWoodDepositThresholdExchange": "existing pending kind without a Web view",
    "C152PuppeteerInterrupt": "existing pending kind without a Web view",
    "WorkPhaseEndOptionalAction": "existing pending kind without a Web view",
    "DiscountedImprovementAction": "E130: existing pending kind without a Web view",
}
PENDING_KIND_ENUM_RE = re.compile(r"\bpub\s+enum\s+PendingKind\s*\{")
PENDING_KIND_REF_RE = re.compile(r"\bPendingKind\s*::\s*([A-Za-z0-9_]+)")
RUST_RAW_STRING_RE = re.compile(r'(?:br|cr|r)(#*)"')
RUST_CHAR_RE = re.compile(r"'(?:\\(?:u\{[0-9a-fA-F_]+\}|x[0-9a-fA-F]{2}|[^\n])|[^'\\\n])'")
EMITTED_TYPE_RE = re.compile(r'"type"\s*:\s*"([a-z0-9_]+)"')
DYNAMIC_PLOW_TYPE_RE = re.compile(r'\(\s*"([a-z0-9_]+)"\s*,\s*"[A-Z]\d{3}"')
CLIENT_TYPE_RE = re.compile(r'decision\??\.type\s*[!=]==?\s*"([a-z0-9_]+)"')
STRING_LITERAL_RE = re.compile(r'"([a-z0-9_]+)"')


def view_sources(root: Path) -> list[Path]:
    paths = [root / name for name in VIEW_SOURCES]
    for pattern in VIEW_SOURCE_GLOBS:
        paths.extend(sorted(root.glob(pattern)))
    return [path for path in paths if path.is_file() and str(path.relative_to(root)).replace("\\", "/") not in SKIP_SOURCES]


def web_presentation_sources(root: Path) -> list[Path]:
    paths = view_sources(root)
    round_boundary = root / "src/round_boundary.rs"
    if round_boundary.is_file():
        paths.append(round_boundary)
    return paths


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
    for path in web_presentation_sources(root):
        literals.update(STRING_LITERAL_RE.findall(path.read_text(encoding="utf-8")))
    return literals


def check_pending_payload_types(root: Path) -> list[tuple[str, str]]:
    referenced = web_presentation_literals(root)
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
                raise ValueError("mismatched delimiter in PendingKind")
            if not stack:
                return i + 1
    raise ValueError("unclosed delimiter in PendingKind")


def skip_space(code: str, pos: int) -> int:
    while pos < len(code) and code[pos].isspace():
        pos += 1
    return pos


def pending_kind_variants(root: Path) -> dict[str, str]:
    path = root / "src/pending.rs"
    if not path.is_file():
        raise ValueError("src/pending.rs is missing")
    text = path.read_text(encoding="utf-8")
    code = rust_code_mask(text)
    matches = list(PENDING_KIND_ENUM_RE.finditer(code))
    if len(matches) != 1:
        raise ValueError("expected exactly one PendingKind enum")
    start = matches[0].end()
    end = balanced_end(code, start - 1) - 1
    variants: dict[str, str] = {}
    pos = skip_space(code, start)
    while pos < end:
        while code[pos] == "#":
            bracket = skip_space(code, pos + 1)
            if code[bracket] != "[":
                raise ValueError("malformed PendingKind variant attribute")
            pos = skip_space(code, balanced_end(code, bracket))
        variant_match = re.match(r"[A-Z][A-Za-z0-9_]*", code[pos:end])
        if not variant_match:
            raise ValueError("unrecognized PendingKind variant")
        name = variant_match.group()
        if name in variants:
            raise ValueError("duplicate PendingKind variant")
        line = text.count("\n", 0, pos) + 1
        variants[name] = f"src/pending.rs:{line}"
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
            raise ValueError(f"unrecognized PendingKind variant suffix: {name}")
        pos = skip_space(code, pos + 1)
    if not variants:
        raise ValueError("PendingKind enum contains no variants")
    return variants


def pending_kind_references(root: Path) -> set[str]:
    refs: set[str] = set()
    for path in web_presentation_sources(root):
        refs.update(PENDING_KIND_REF_RE.findall(rust_code_mask(path.read_text(encoding="utf-8"))))
    return refs


def check_pending_kind_variants(root: Path) -> list[tuple[str, str]]:
    refs = pending_kind_references(root)
    return [
        (name, location)
        for name, location in sorted(pending_kind_variants(root).items())
        if name not in refs and name not in PENDING_KIND_ALLOWLIST
    ]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path(__file__).resolve().parents[1])
    args = parser.parse_args(argv)
    missing = check(args.root)
    pending_missing = check_pending_payload_types(args.root)
    try:
        kind_missing = check_pending_kind_variants(args.root)
    except (ValueError, OSError) as error:
        print(f"Cannot verify PendingKind references: {error}", file=sys.stderr)
        return 1
    if missing or pending_missing or kind_missing:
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
        return 1
    print("Web decision type wiring: ok")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
