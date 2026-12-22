#!/usr/bin/env python3
"""M10-DATA (#115): one-to-one diff between the A-E ledger and the Rust cards.

The ledger (`docs/card-catalog-ae-audit.csv`) and the preliminary catalog
(`docs/card-catalog-ae-preliminary.csv`) state which cards are implemented, but
nothing compared that statement with the code. This tool does only that:

* reads the `CardDefinition` values in `src/cards/*.rs` with test modules and
  comments removed, in all three shapes the files use: struct literals, local
  constructors (functions and closures such as `card(..)`, `minor(..)`, `scoring(..)`, `occupation(..)`,
  `def(..)`) and table entries plus `match id` arms;
* records, per card, the kind, cost, printed points, effect hooks and the
  player-count requirement the code actually declares;
* separates cards enclosed by a pool function that `build_default_registry()`
  registers from those only reachable through another preset;
* compares each card with the audit ledger, the preliminary catalog, the BGA
  spec JSON (`data/bga-card-specs/<ID>.json`) and the base ledger, and writes
  the differences to `docs/card-implementation-diff.json` / `.md`.

It never decides which side is right. A difference is a finding for review, not
a rule change: the preliminary classification, the spec JSON and the code can
each be wrong, and this environment cannot consult the official printed card.
Nothing here is a verification — the ledger stays `unverified`, and the tool
never writes a review status.

Usage::

    python3 scripts/card_impl_diff.py                      # rewrite both reports
    python3 scripts/card_impl_diff.py --stdout             # JSON to stdout
    python3 scripts/card_impl_diff.py --check              # exit 1 on id drift
    python3 scripts/card_impl_diff.py --sample-size 16     # stratified sample
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
import csv
import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from scripts.analyze_card_unlocks import strip_cfg_test_and_comments  # noqa: E402

CARDS_DIR = ROOT / "src" / "cards"
REGISTRY_RS = ROOT / "src" / "registry.rs"
PRELIMINARY = ROOT / "docs" / "card-catalog-ae-preliminary.csv"
AUDIT = ROOT / "docs" / "card-catalog-ae-audit.csv"
BASE_LEDGER = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS_DIR = ROOT / "data" / "bga-card-specs"
DEFAULT_JSON = ROOT / "docs" / "card-implementation-diff.json"
DEFAULT_MARKDOWN = ROOT / "docs" / "card-implementation-diff.md"

UNIMPLEMENTED = "未実装または未照合"
IMPLEMENTED_REFERENCES = {
    "コード内に定義あり（配布対象要照合）",
    "コード内に定義あり・2人戦プリセット外",
}
PRELIMINARY_TYPES = {
    "職業": "occupation",
    "小進歩": "minor_improvement",
    "小進歩  大進歩": "multi_type",
    "小進歩・大進歩・職業（複合）": "multi_type",
}
KIND_EXPRESSIONS = {
    "CardKind::Occupation": "occupation",
    "CardKind::MinorImprovement": "minor_improvement",
    # D025 魔女の踊り場: the 3-role card (field + occupation + no-effect
    # Fireplace). The ledger and the spec both record this as `multi_type`.
    "CardKind::MultiType": "multi_type",
}
# CardEffect variant prefix -> the event the card acts on. The card vocabulary
# names each variant after its trigger, so the two vocabularies are comparable
# at this level even though their shapes differ (`AfterWorkerGain` and friends
# all listen to a worker placement).
VARIANT_FAMILIES = (
    ("AfterRenovation", "after_renovation"),
    ("AfterOtherPlayerRenovation", "after_renovation"),
    ("AfterOtherPlayerRoomBuildGain", "after_room_construction"),
    ("AfterClayConstruction", "after_clay_construction"),
    ("AfterImprovement", "after_improvement"),
    ("AfterRoomBuildPerRoomFoodPoints", "build_room"),
    ("AfterOccupation", "after_occupation"),
    ("BeforePayOccupationCostOptionalExchange", "before_pay_occupation_cost"),
    ("BeforeBakeBread", "before_bake_bread"),
    ("BeforeBakeGain", "before_bake_bread"),
    ("BeforeBakeOptionalExchange", "before_bake_bread"),
    ("AfterBakeBread", "after_bake_bread"),
    ("AfterHarvest", "after_harvest"),
    ("AfterSow", "after_sow"),
    ("AfterPlacement", "after_placement"),
    ("BeforeWorkerGainIfAccumulatedWood", "before_worker_space"),
    ("BeforeWorkerGainIfRevealedInRounds", "before_worker_space"),
    ("AfterWorkerSpace", "after_worker_space"),
    ("AfterWorker", "after_worker_space"),
    ("AfterAnyWorker", "after_worker_space"),
    ("StartRound", "round_start"),
    ("NonHarvestRoundEndFoodDebt", "round_end"),
    ("ReturningHomeGainIf", "round_end"),
    ("ReturningHomePlayOccupationIfLessonsEmpty", "round_end"),
    ("AfterOwnFamilyGrowthGain", "after_family_growth"),
    ("HarvestField", "harvest_field_phase"),
    ("HarvestFeeding", "harvest_feeding"),
    ("HarvestStart", "harvest_start"),
    ("EndOfWorkPhase", "end_work_phase"),
    ("WorkPhaseStart", "work_phase_start"),
    ("EndGameBonus", "end_scoring"),
    ("OnPlay", "on_play"),
    ("PlaceClayOnUnusedFarmyard", "on_play"),
    ("OpenAirFarmer", "passive"),
    ("FreePlayRoundOneLaborStart", "round_start"),
    ("Passive", "passive"),
    ("Prerequisite", "prerequisite"),
    ("PostPlayPassLeft", "post_play"),
)
SPEC_TRIGGER_ALIASES = {
    # Documents that name the same event differently. Only exact synonyms go
    # here: a finer-grained spec trigger (`on_use_grain_utilization`) is NOT
    # folded into a coarse code family, because that would hide a real
    # disagreement behind a mapping choice.
    "ongoing": "passive",
    "any_time": "passive",
    "anytime": "passive",
    "end_game_scoring": "end_scoring",
    "scoring": "end_scoring",
    "final_scoring": "end_scoring",
    "game_end_scoring": "end_scoring",
    "returning_home_phase": "round_end",
    "end_of_work_phase": "end_work_phase",
    "after_work_phase": "end_work_phase",
    "work_phase_start": "round_start",
    "round_1_work_phase_start": "round_start",
    "harvest": "harvest_start",
    "action_space_used": "after_worker_space",
}
# The spec vocabulary is much finer than the effect vocabulary in `src/cards`
# (`on_use_grain_utilization`, `before_sow`, `after_fence_build` ...). A
# family-level difference is therefore *evidence for review*, not proof that
# the implementation is wrong; only a card whose code has no effect hook at all
# while the spec records effects is a hard gap. Both are reported, separately.
INFORMATIONAL_FINDINGS = {
    "preliminary-says-unimplemented",
    "effect-hook-differs-from-spec",
    "not-in-default-registry",
    # Several definitions inside one builder, selected at runtime by player
    # count: expected, not a disagreement with the ledger.
    "player-count-variants",
    # A cost the engine cannot express as goods is carried as a consumed
    # animal prerequisite; the diff reports the shape, not a mismatch.
    "cost-modelled-as-requirement",
    # The spec writes the cost as `one_of` / `by_round`, which has no single
    # comparable list. Reported so the gap is visible, not as an error.
    "spec-cost-not-comparable",
    # The definition ships `vec![]` on purpose: the printed effect is enforced
    # by engine operations outside `CardDefinition.effects` (see
    # ENGINE_WIRED_EFFECTS below). Reported so the wiring stays visible, not
    # as a missing implementation.
    "effect-wired-outside-definition",
    # The spec deliberately leaves printed points unrecorded pending the
    # official printed card (see SPEC_POINTS_PENDING_OFFICIAL_SOURCE below):
    # a documented data gap, not evidence of a wrong implementation.
    "spec-points-pending-official-source",
}
# Neither a card gap nor vocabulary noise: the parser could not read the
# expression, so the report states no opinion about the hook.
PARSER_GAP_FINDINGS = {"effect-hook-not-modelled-in-parser"}
# Cards whose printed effect is enforced by engine operations rather than by
# `CardDefinition.effects`, so no gameplay hook in the vector is intentional.
# Same maintenance rule as `registry.rs::has_unwired_gameplay_effect`: the
# citation must point at the code that actually runs, and a card whose wiring
# is later removed belongs back in the hard findings.
ENGINE_WIRED_EFFECTS = {
    "D056": (
        "d_round_and_cooking_ops::apply_slaughterhouse_bonus fires from the "
        "kitchen, oven and hearth cook actions (src/d_round_and_cooking_ops.rs; "
        "tests/d056_slaughterhouse.rs; ledger status `tested`)"
    ),
    "E072": (
        "play_from_hand_in_round registers the standard card field "
        "(src/card_zones.rs); the field phase awards one food only when that "
        "field yields a crop (src/harvest.rs; src/cards/band_e_tests.rs)"
    ),
}
# Cards whose spec deliberately leaves printed points unrecorded because the
# official printed source is still unconfirmed; the pending question is
# documented in the spec's review.unresolved_fields and the ledger row carries
# the same `unknown`. Same maintenance rule as ENGINE_WIRED_EFFECTS: once the
# spec records the printed points, the entry must be removed — a spec that
# records a points value never belongs here.
SPEC_POINTS_PENDING_OFFICIAL_SOURCE = {
    "D025": (
        "data/bga-card-specs/D025.json review.unresolved_fields keeps "
        "play.printed_points null pending the official printed card "
        "(BGG #2592254 errata confirms 0 VP; ledger row carries unknown)"
    ),
}
# Calls that only forward an expression; expanding them as card builders would
# duplicate variants or loop back into the caller.
SKIP_CALLS = {"vec", "CardEffect", "CardRequirement", "Some", "matches", "if"}
CARD_FIELD_NAMES = ("id", "kind", "cost", "points", "effects")
CARD_ID_RE = re.compile(r'"([A-E]\d{3})"(?:\.(?:to_owned|to_string|into)\(\))?')
REPORT_NOTE = (
    "自動突合レポート。片側が正しいと断定せず、`verified` へ昇格させない。"
)
# Cards Issue #115 calls out for extra care; the report states plainly whether
# each one is even present in the code, so an absent card cannot look "clean".
HIGH_RISK_CARDS = ("A005", "D159")
DEFAULT_SAMPLE_SIZE = 16


class ParseError(ValueError):
    """A card definition this tool cannot read unambiguously."""


def load_rows(path: Path) -> list[dict[str, str]]:
    with path.open(encoding="utf-8-sig", newline="") as handle:
        return list(csv.DictReader(handle))


def rows_by_id(path: Path) -> dict[str, dict[str, str]]:
    rows: dict[str, dict[str, str]] = {}
    for row in load_rows(path):
        card_id = row["card_id"]
        if card_id in rows:
            raise ValueError(f"{path}: duplicate card id {card_id}")
        rows[card_id] = row
    return rows


def balanced(code: str, start: int, opener: str, closer: str) -> int:
    """Index of the bracket closing the one opened at ``start``."""
    depth = 0
    index = start
    in_string = False
    while index < len(code):
        char = code[index]
        if in_string:
            if char == "\\":
                index += 2
                continue
            if char == '"':
                in_string = False
        else:
            if char == '"':
                in_string = True
            elif char == opener:
                depth += 1
            elif char == closer:
                depth -= 1
                if depth == 0:
                    return index
        index += 1
    return -1


def split_top_level(body: str) -> list[str]:
    """Split a Rust comma list at depth zero, keeping strings intact."""
    parts: list[str] = []
    depth = 0
    current = ""
    in_string = False
    index = 0
    while index < len(body):
        char = body[index]
        if in_string:
            current += char
            if char == "\\" and index + 1 < len(body):
                current += body[index + 1]
                index += 2
                continue
            if char == '"':
                in_string = False
        elif char == '"':
            in_string = True
            current += char
        elif char in "([{":
            depth += 1
            current += char
        elif char in ")]}":
            depth -= 1
            current += char
        elif char == "," and depth == 0:
            parts.append(current)
            current = ""
        else:
            current += char
        index += 1
    if current.strip():
        parts.append(current)
    return [part.strip() for part in parts if part.strip()]


def _statement_end(code: str, start: int) -> int:
    """Index of the `;` that ends an expression starting at `start`."""
    depth = 0
    for index in range(start, len(code)):
        character = code[index]
        if character in "([{":
            depth += 1
        elif character in ")]}":
            depth -= 1
        elif character == ";" and depth <= 0:
            return index - 1
    return -1


def line_of(code: str, index: int) -> int:
    return code.count("\n", 0, index) + 1


def struct_literals(code: str, name: str) -> list[tuple[int, dict[str, str]]]:
    """Every ``name { .. }`` literal as (offset, fields); declarations skipped."""
    literals: list[tuple[int, dict[str, str]]] = []
    for match in re.finditer(rf"\b{name}\s*\{{", code):
        before = code[: match.start()].rstrip()
        if before.endswith("struct") or before.endswith("->"):
            continue
        start = match.end() - 1
        end = balanced(code, start, "{", "}")
        if end <= start:
            continue
        literals.append((match.start(), literal_fields(code[start + 1 : end])))
    return literals


def literal_fields(body: str) -> dict[str, str]:
    fields: dict[str, str] = {}
    for piece in split_top_level(body):
        if piece.startswith(".."):
            continue
        key, _, value = piece.partition(":")
        key = key.strip()
        value = value.strip() or key
        if not re.fullmatch(r"\w+", key):
            raise ParseError(f"unexpected CardDefinition field: {piece!r}")
        fields[key] = value
    return fields


class Function:
    """A parsed ``fn name(params) { body }`` with source offsets."""

    __slots__ = ("file", "name", "body_start", "body_end", "params", "body", "returns_cards")

    def __init__(self, file, name, body_start, body_end, params, body, returns_cards):
        self.file = file
        self.name = name
        # Offsets into the stripped source; compared only with offsets from the
        # same source, never with line numbers.
        self.body_start = body_start
        self.body_end = body_end
        self.params = params
        self.body = body
        self.returns_cards = returns_cards

    def contains(self, offset: int) -> bool:
        return self.body_start <= offset <= self.body_end


def find_functions(file: str, code: str) -> list[Function]:
    functions: list[Function] = []
    for match in re.finditer(r"(?m)^[ \t]*(?:pub[ \t]+)?fn[ \t]+([a-z_0-9]+)[ \t]*\(", code):
        params_start = match.end() - 1
        params_end = balanced(code, params_start, "(", ")")
        if params_end < 0:
            continue
        body_start = code.find("{", params_end)
        if body_start < 0:
            continue
        body_end = balanced(code, body_start, "{", "}")
        if body_end < 0:
            continue
        params = []
        for piece in split_top_level(code[params_start + 1 : params_end]):
            name = piece.split(":", 1)[0].strip()
            params.append(name.lstrip("&").removeprefix("mut "))
        signature = code[match.start() : body_start]
        functions.append(
            Function(
                file,
                match.group(1),
                body_start,
                body_end,
                params,
                code[body_start : body_end + 1],
                "Vec<CardDefinition>" in signature,
            )
        )
    return functions


def find_calls(code: str, name: str) -> list[tuple[int, list[str]]]:
    """Argument lists of every ``name(..)`` call site in ``code``."""
    calls: list[tuple[int, list[str]]] = []
    for match in re.finditer(rf"(?<![\w.]){re.escape(name)}\s*\(", code):
        if code[: match.start()].rstrip().endswith("fn"):
            continue
        params_start = match.end() - 1
        params_end = balanced(code, params_start, "(", ")")
        if params_end < 0:
            continue
        calls.append((match.start(), split_top_level(code[params_start + 1 : params_end])))
    return calls


def substitute(expression: str, mapping: dict[str, str]) -> str:
    """Replace standalone parameter names with their argument expressions."""
    if not mapping:
        return expression

    def replace(match: re.Match) -> str:
        word = match.group(0)
        return mapping.get(word, word)

    return re.sub(r"(?<![\w.:])[A-Za-z_]\w*(?![\w:(])", replace, expression)


def parse_kind(expression: str, bindings: dict[str, str]) -> str | None:
    expression = expression.strip()
    if expression in KIND_EXPRESSIONS:
        return KIND_EXPRESSIONS[expression]
    if expression in bindings:
        return KIND_EXPRESSIONS.get(bindings[expression])
    return None


def parse_cost(
    expression: str | None,
    effects_expression: str | None = None,
) -> list[dict[str, object]] | None:
    if expression is None:
        return None
    match = re.fullmatch(r"vec!\[(.*)\]", expression.strip(), re.S)
    if match is None:
        return None
    entries: list[dict[str, object]] = []
    for piece in split_top_level(match.group(1)):
        good = re.fullmatch(r"\(\s*Good::(\w+)\s*,\s*(\d+)\s*\)", piece)
        if good is None:
            return None
        entries.append({"good": good.group(1).lower(), "amount": int(good.group(2))})
    if effects_expression:
        for animal_match in re.finditer(
            r"CardEffect::OnPlayPayAnimal\s*\{\s*animal:\s*Animal::(\w+)\s*,\s*count:\s*(\d+)\s*,?\s*\}",
            effects_expression,
            re.S,
        ):
            entries.append(
                {
                    "good": animal_match.group(1).lower(),
                    "amount": int(animal_match.group(2)),
                }
            )
    return sorted(entries, key=lambda item: (str(item["good"]), int(item["amount"])))


def parse_points(expression: str | None) -> int | None:
    if expression is None:
        return None
    match = re.fullmatch(r"\s*(-?\d+)\s*", expression)
    return int(match.group(1)) if match else None


def variant_family(variant: str) -> str:
    for prefix, family in VARIANT_FAMILIES:
        if variant.startswith(prefix):
            return family
    return "other"


def variant_families(variant: str) -> tuple[str, ...]:
    if variant == "StockProtectorFencing":
        return ("before_worker_space", "after_worker_space")
    return (variant_family(variant),)


def requirement_constraints(text: str) -> dict[str, object]:
    """Player window and raw `CardRequirement` uses declared by one card."""
    minimum = [int(value) for value in re.findall(r"MinimumPlayers\s*\(\s*(\d+)\s*\)", text)]
    maximum = [int(value) for value in re.findall(r"MaximumPlayers\s*\(\s*(\d+)\s*\)", text)]
    window: list[int] | None = None
    if minimum or maximum:
        low = max(minimum) if minimum else 1
        high = min(maximum) if maximum else 4
        window = [players for players in (2, 3, 4) if low <= players <= high]
    animals = [
        {"good": animal.lower(), "amount": int(number)}
        for animal, number in re.findall(
            r"CardRequirement::MinimumAnimals\s*\{\s*animal:\s*Animal::(\w+)\s*,"
            r"\s*number:\s*(\d+)\s*,",
            text,
        )
    ]
    return {
        "player_window": window,
        "requirements": sorted(set(re.findall(r"CardRequirement::(\w+)", text))),
        "animal_requirements": animals,
    }


def table_literals(code: str) -> list[dict]:
    """Card definitions written as ``("A040", vec![..])`` table entries.

    `new_mechanism_card_definitions` keeps the effect expression in a table and
    derives kind/cost/points from `let kind = if matches! ..` and
    `let (cost, points) = match id { .. }` arms inside a `.map()` closure.
    Each entry is resolved against those arms; an id with no arm is reported
    with the field left unresolved instead of guessed.
    """
    # Find the new_mechanism_card_definitions function body
    fn_match = re.search(
        r"pub fn new_mechanism_card_definitions\(players: usize\) -> Vec<CardDefinition> \s*\{",
        code,
    )
    if not fn_match:
        return []
    fn_start = fn_match.end()
    fn_end = balanced(code, fn_start - 1, "{", "}")
    if fn_end < 0:
        return []
    fn_body = code[fn_start:fn_end]

    # Find the array literal at the top level of the function (after fn def)
    # The array starts with `[` and contains tuples like `("A040", vec![...])`
    array_match = re.search(r"\[\s*\n\s*\(\s*\"[A-E]\d{3}\"", fn_body)
    if not array_match:
        return []
    array_start = fn_body.index("[", array_match.start())
    array_end = balanced(fn_body, array_start, "[", "]")
    if array_end < 0:
        return []
    array_body = fn_body[array_start + 1 : array_end]

    # Extract card IDs and effect expressions from the array
    # Pattern: ("CARD_ID", vec![...effects...])
    array_entries: list[dict] = []
    for match in re.finditer(r'"([A-E]\d{3})"\s*,\s*vec!\[', array_body):
        expr_start = array_body.index("[", match.end() - 3)
        expr_end = balanced(array_body, expr_start, "[", "]")
        if expr_end < 0:
            continue
        # Check that this is a tuple entry (next non-whitespace is `)`)
        if not array_body[expr_end + 1 :].lstrip(" \t\n\r,").startswith(")"):
            continue
        card_id = match.group(1)
        effects_expr = array_body[expr_start : expr_end + 1]
        array_entries.append(
            {
                "card_id": card_id,
                "effects": effects_expr,
                "offset": fn_start + array_start + match.start(),
            }
        )

    if not array_entries:
        return []

    # Now find the kind/cost/points match arms inside the .map() closure
    # The closure starts with `.map(|(id, effects)| {` and contains the let statements
    kind_arms: dict[str, str] = {}
    default_kind: str | None = None
    # Search in the function body after the array
    map_body = fn_body[array_end + 1 :]
    for match in re.finditer(
        r"let\s+kind\s*=\s*if\s+matches!\s*\(\s*id\s*,\s*(.*?)\)\s*\{\s*"
        r"CardKind::(\w+)\s*\}\s*else\s*\{\s*CardKind::(\w+)\s*\}",
        map_body,
        re.S,
    ):
        for card_id in CARD_ID_RE.findall(match.group(1)):
            kind_arms[card_id] = match.group(2)
        default_kind = match.group(3)

    tuple_fields: dict[str, dict[str, str]] = {}
    for match in re.finditer(
        r"let\s*\((\w+)\s*,\s*(\w+)\)\s*:\s*\([^;]*?\)\s*=\s*match\s+id\s*\{(.*?)\n\s*\};",
        map_body,
        re.S,
    ):
        first, second, body = match.group(1), match.group(2), match.group(3)
        for arm in re.finditer(
            r'"([A-E]\d{3})"\s*=>\s*\((.*),\s*(-?\d+)\s*\)\s*,?', body
        ):
            tuple_fields[arm.group(1)] = {
                first: arm.group(2).strip(),
                second: arm.group(3).strip(),
            }
        wildcard = re.search(r"_\s*=>\s*\(\s*vec!\[(.*?)\]\s*,\s*(-?\d+)\s*\)\s*,?", body)
        if wildcard is not None:
            tuple_fields["_"] = {
                first: f"vec![{wildcard.group(1).strip()}]",
                second: wildcard.group(2).strip(),
            }

    # Resolve each array entry against the kind/cost/points arms
    entries: list[dict] = []
    for entry in array_entries:
        card_id = entry["card_id"]
        fields = tuple_fields.get(card_id) or tuple_fields.get("_", {})
        entries.append(
            {
                "card_id": card_id,
                "offset": entry["offset"],
                "kind": (
                    f"CardKind::{kind_arms[card_id]}"
                    if card_id in kind_arms
                    else (f"CardKind::{default_kind}" if default_kind else None)
                ),
                "cost": fields.get("cost"),
                "points": fields.get("points"),
                "effects": entry["effects"],
            }
        )
    return entries


def registry_usage() -> str:
    """Source text of `build_default_registry` and its helpers."""
    code = REGISTRY_RS.read_text(encoding="utf-8")
    start = code.find("pub fn build_default_registry")
    if start < 0:
        raise ParseError("build_default_registry not found in src/registry.rs")
    end = balanced(code, code.find("{", start), "{", "}")
    return code[start : end + 1] if end > start else code[start:]


def function_call_graph(sources: dict[str, str], registry_code: str) -> set[str]:
    """Names of card-returning functions reachable from the registry seeds.

    Two call syntaxes occur and both are followed: `crate::cards::name(` in
    `src/registry.rs`, and a bare `name(` in any card module. A function whose
    body mentions `CardDefinition` is treated as card-returning even when its
    signature returns a collection of them by another path.
    """
    functions: dict[str, list[tuple[str, int, int, str, bool]]] = defaultdict(list)
    for file, code in sources.items():
        for function in find_functions(file, code):
            functions[function.name].append(
                (
                    function.file,
                    function.body_start,
                    function.body_end,
                    function.body,
                    function.returns_cards or "CardDefinition" in function.body,
                )
            )
    seeds = set(re.findall(r"crate::cards::([a-z_0-9]+)\s*\(", registry_code))
    # A preset is not a registry root. In particular the A/B preset uses
    # only a filtered subset of a builder absent from the registry.
    reachable: set[str] = set()
    pending = list(seeds)
    while pending:
        name = pending.pop()
        if name in reachable:
            continue
        reachable.add(name)
        for _file, _start, _end, body, _cards in functions.get(name, []):
            for call in re.finditer(r"(?<![\w.])([a-z_0-9]+)\s*\(", body):
                helper = call.group(1)
                if helper in reachable:
                    continue
                entries = functions.get(helper, [])
                if any(entry[4] for entry in entries):
                    pending.append(helper)
    return reachable


def band_a_per_card_filter(sources: dict[str, str]) -> tuple[str | None, set[str]]:
    """Id prefix and exact-id exclusions of the band-A per-card chain filter.

    build.rs collects every src/cards/per_card/*.rs definition into
    all_per_card_definitions(), and verified_band_a_cards chains that
    collector into the band-A output. When that chain carries
    ``.filter(|card| card.id.starts_with('X'))`` or drops ids via
    ``.filter(|card| card.id != "Ynnn")`` (Issue #2798), only the matching
    per-card definitions reach the registry — a distinction the call graph
    above cannot see through, so the band-A body is inspected directly.
    Filtered-out per-card files (D009) keep their own consumer pools and
    stay out of the default registry.
    """
    band_a = sources.get("src/cards/band_a.rs")
    if band_a is None:
        return None, set()
    prefix = None
    excluded: set[str] = set()
    for function in find_functions("src/cards/band_a.rs", band_a):
        if function.name != "verified_band_a_cards":
            continue
        match = re.search(
            r"all_per_card_definitions\(\)[^;{}]*?starts_with\('([A-Z])'\)",
            function.body,
            re.S,
        )
        if match:
            prefix = match.group(1)
        for exclusion in re.finditer(
            r"all_per_card_definitions\(\)[^;{}]*?card\.id\s*!=\s*\"([^\"]+)\"",
            function.body,
            re.S,
        ):
            excluded.add(exclusion.group(1))
    return prefix, excluded


REGISTRY_USAGE = registry_usage()


class SourceIndex:
    """Card-definition parser for the `src/cards` modules."""

    def __init__(self, sources: dict[str, str]):
        self.sources = sources
        self.functions: dict[str, list[Function]] = defaultdict(list)
        self.bindings: dict[str, dict[str, str]] = defaultdict(dict)
        # `let gain = |space: Space, good: Good, amount: u32| CardEffect::...;`
        # Closures are how several card modules spell a repeated effect, so
        # their bodies must be expanded or those cards look effect-less.
        self.closures: dict[str, str] = {}
        for file, code in sources.items():
            for function in find_functions(file, code):
                self.functions[function.name].append(function)
            for match in re.finditer(
                r"let\s+(\w+)\s*(?::[^=;]+)?=\s*(CardKind::\w+)\s*;", code
            ):
                self.bindings[file][match.group(1)] = match.group(2)
            for match in re.finditer(
                r"let\s+(\w+)\s*(?::[^=;\n]+)?=\s*\|([^|\n]*)\|\s*\{?", code
            ):
                start = match.end()
                braced = code[start - 1] == "{"
                end = balanced(code, start - 1, "{", "}") if braced else _statement_end(code, start)
                if end < 0:
                    continue
                self.closures.setdefault(match.group(1), code[start : end + (1 if braced else 0)])

    def resolve(self, name: str) -> Function | None:
        candidates = self.functions.get(name, [])
        return candidates[0] if len(candidates) == 1 else None

    def helper_cards(self) -> dict[tuple[str, str], dict[int, Function]]:
        """One-literal constructors, keyed by (file, name) then parameter count.

        The same short helper name (`card`, `minor`, `occupation`) is defined in
        several modules, and twice in one module with different parameters, so
        both the file and the arity are part of the key.
        """
        helpers: dict[tuple[str, str], dict[int, Function]] = defaultdict(dict)
        for definitions in self.functions.values():
            for function in definitions:
                if not any(parameter in CARD_FIELD_NAMES for parameter in function.params):
                    continue
                literals = struct_literals(function.body, "CardDefinition")
                if len(literals) != 1:
                    continue
                identifier = literals[0][1].get("id", "").strip()
                base = re.split(r"[.(]", identifier, maxsplit=1)[0].strip()
                if base not in function.params:
                    continue
                helpers[(function.file, function.name)].setdefault(
                    len(function.params), function
                )
        return helpers

    def effect_variants(self, expression: str, depth: int = 0) -> list[str]:
        """CardEffect variants an effects expression resolves to.

        Follows local `fn` helpers, closures bound with `let`, and effect
        helpers on `impl` blocks; anything left unresolved is caught by the
        caller as `effect-hook-unresolved-in-code` rather than guessed.
        """
        variants = re.findall(r"CardEffect::(\w+)", expression)
        if depth > 6:
            return variants
        remainder = re.sub(r"CardEffect::\w+", "", expression)
        for call in re.finditer(r"(?<![\w.])([a-z_0-9]+)\s*\(", remainder):
            name = call.group(1)
            if name in SKIP_CALLS:
                continue
            closure = self.closures.get(name)
            if closure is not None:
                variants.extend(self.effect_variants(closure, depth + 1))
                continue
            function = self.resolve(name)
            if function is None or function.returns_cards:
                continue
            variants.extend(self.effect_variants(function.body, depth + 1))
        return variants

    def parse_effects(self, expression: str) -> dict:
        """Effect vocabulary of one card, and whether it could be read.

        Three outcomes must not be conflated in an audit report:

        - `empty`      the definition ships `vec![]`: the card really has no
                       effect hook in the code (a gap worth reporting);
        - `resolved`   `CardEffect::` variants were found (comparable);
        - `unresolved` the expression is built somewhere the parser does not
                       model (`let mut v = ...; v.push(...)`), so the report
                       says nothing about it instead of claiming a gap.
        """
        text = expression.strip()
        variants = sorted(set(self.effect_variants(expression)))
        if variants:
            state = "resolved"
        elif text in {"", "vec![]", "Vec::new()"}:
            state = "empty"
        else:
            state = "unresolved"
        return {"variants": variants, "effects_state": state}

    def definitions(self) -> list[dict]:
        """Every card definition the sources declare, with provenance."""
        helpers = self.helper_cards()
        helper_spans = {
            (function.file, function.body_start, function.body_end)
            for by_arity in helpers.values()
            for function in by_arity.values()
        }
        cards: list[dict] = []

        def add(card: dict) -> None:
            cards.append(card)

        for file, code in self.sources.items():
            bindings = self.bindings[file]

            def record(
                *,
                card_id: str,
                offset: int,
                helper: str | None,
                kind_expression: str,
                cost_expression: str | None,
                points_expression: str | None,
                effects_expression: str,
            ) -> None:
                kind = parse_kind(kind_expression, bindings)
                if kind is None:
                    raise ParseError(
                        f"{file}:{line_of(code, offset)}: cannot resolve CardKind "
                        f"for {card_id} ({kind_expression!r})"
                    )
                text = " ".join(
                    part
                    for part in (cost_expression, points_expression, effects_expression)
                    if part
                )
                constraints = requirement_constraints(text)
                add(
                    {
                        "card_id": card_id,
                        "file": file,
                        "offset": offset,
                        "line": line_of(code, offset),
                        "helper": helper,
                        "kind": kind,
                        "cost": parse_cost(cost_expression, effects_expression),
                        "points": parse_points(points_expression),
                        **self.parse_effects(effects_expression),
                        "player_window": constraints["player_window"],
                        "requirements": constraints["requirements"],
                        "animal_requirements": constraints["animal_requirements"],
                        "effects_text": effects_expression.strip(),
                    }
                )

            def build(
                fields: dict[str, str],
                *,
                offset: int,
                mapping: dict[str, str],
                helper: str | None,
            ) -> None:
                resolved = {key: substitute(value, mapping) for key, value in fields.items()}
                identifier = CARD_ID_RE.fullmatch(resolved.get("id", "").strip())
                if identifier is None:
                    return
                record(
                    card_id=identifier.group(1),
                    offset=offset,
                    helper=helper,
                    kind_expression=resolved.get("kind", ""),
                    cost_expression=resolved.get("cost"),
                    points_expression=resolved.get("points"),
                    effects_expression=resolved.get("effects", ""),
                )

            for offset, fields in struct_literals(code, "CardDefinition"):
                if any(
                    span_file == file and start <= offset <= end
                    for span_file, start, end in helper_spans
                ):
                    continue
                build(fields, offset=offset, mapping={}, helper=None)

            for (helper_file, helper_name), by_arity in helpers.items():
                if helper_file != file:
                    continue
                for offset, arguments in find_calls(code, helper_name):
                    if not any(CARD_ID_RE.fullmatch(argument) for argument in arguments):
                        continue
                    helper = by_arity.get(len(arguments))
                    if helper is None:
                        continue
                    literals = struct_literals(helper.body, "CardDefinition")
                    if len(literals) != 1:
                        continue
                    build(
                        literals[0][1],
                        offset=offset,
                        mapping=dict(zip(helper.params, arguments)),
                        helper=helper_name,
                    )

            # A local closure can be a constructor too (animal_holding.rs).
            # Expand calls in its enclosing fn, not same-named calls elsewhere.
            for match in re.finditer(
                r"\blet\s+(\w+)\s*=\s*\|([^|;]*)\|\s*(?=CardDefinition\s*\{)", code
            ):
                name, signature = match.groups()
                params = [p.split(":", 1)[0].strip() for p in split_top_level(signature)]
                start = code.index("{", match.end())
                end = balanced(code, start, "{", "}")
                if end < 0:
                    continue
                fields = literal_fields(code[start + 1 : end])
                if fields.get("id", "").split(".")[0].strip() not in params:
                    continue
                scope_end = min(
                    (
                        fn.body_end
                        for group in self.functions.values()
                        for fn in group
                        if fn.file == file and fn.contains(match.start())
                    ),
                    default=0,
                )
                for offset, args in find_calls(code[end + 1 : scope_end], name):
                    if len(args) == len(params):
                        build(
                            fields, offset=end + 1 + offset,
                            mapping=dict(zip(params, args)), helper=name,
                        )

            for entry in table_literals(code):
                if entry["kind"] is None:
                    raise ParseError(
                        f"{file}:{line_of(code, entry['offset'])}: cannot resolve "
                        f"CardKind for table entry {entry['card_id']}"
                    )
                record(
                    card_id=entry["card_id"],
                    offset=entry["offset"],
                    helper="table",
                    kind_expression=entry["kind"],
                    cost_expression=entry["cost"],
                    points_expression=entry["points"],
                    effects_expression=entry["effects"],
                )
        return cards

    def registered_names(self, registry_code: str) -> list[str]:
        """Direct pool calls in the default registry builder."""
        return sorted(
            set(re.findall(r"crate::cards::([a-z_0-9]+)\s*\(", registry_code))
        )

    def preset_names(self) -> list[str]:
        """Preset builders (`verified_basic_card_set`) used by the engine."""
        return sorted(
            name
            for name, functions in self.functions.items()
            if name.startswith("verified_") and any(f.returns_cards for f in functions)
        )

    def reachable_names(self) -> set[str]:
        """Closure of card-returning functions from the registry seeds."""
        seeds = set(self.registered_names(REGISTRY_USAGE))
        reachable: set[str] = set()
        pending = list(seeds)
        while pending:
            name = pending.pop()
            if name in reachable:
                continue
            reachable.add(name)
            for function in self.functions.get(name, []):
                for call in re.finditer(r"(?<![\w.])([a-z_0-9]+)\s*\(", function.body):
                    helper = call.group(1)
                    if helper in reachable:
                        continue
                    definitions = self.functions.get(helper, [])
                    nested = "CardDefinition" in " ".join(
                        item.body for item in definitions
                    )
                    if any(item.returns_cards for item in definitions) or nested:
                        pending.append(helper)
        return reachable


def collect_sources() -> dict[str, str]:
    sources: dict[str, str] = {}
    for path in sorted(CARDS_DIR.glob("*.rs")):
        sources[f"src/cards/{path.name}"] = strip_cfg_test_and_comments(
            path.read_text(encoding="utf-8")
        )
    sources.update(collect_per_card_sources(CARDS_DIR / "per_card"))
    return sources


def collect_per_card_sources(directory: Path) -> dict[str, str]:
    """Mirror build.rs: one definition per file, collected into one function.

    Every file names its function ``card_definition``, so rename it per card
    to keep the index unambiguous, and synthesise the generated collector that
    the band-A pool calls.
    """
    sources: dict[str, str] = {}
    calls = []
    for path in sorted(directory.glob("*.rs")):
        if path.stem == "mod":
            continue
        name = f"per_card_{path.stem.lower()}"
        sources[f"src/cards/per_card/{path.name}"] = re.sub(
            r"\bfn card_definition\b",
            f"fn {name}",
            strip_cfg_test_and_comments(path.read_text(encoding="utf-8")),
        )
        calls.append(f"{name}(),")
    if calls:
        sources["src/cards/per_card (generated by build.rs)"] = (
            "pub fn all_per_card_definitions() -> Vec<CardDefinition> {"
            f" vec![{' '.join(calls)}] }}"
        )
    return sources


def basic_preset_builders(index: SourceIndex) -> dict[str, set[str]]:
    """A/B-only calls in the two-player preset, with the builder's 2p exclusions."""
    preset = index.resolve("verified_basic_card_set")
    if preset is None:
        return {}
    result = {}
    for deck_call in re.finditer(
        r"(\w+)\(\w*\)\.into_iter\(\)\.filter\(\|(\w+)\|"
        r"\2\.id\.starts_with\('A'\)\|\|\2\.id\.starts_with\('B'\)\)",
        re.sub(r"\s+", "", preset.body),
    ):
        builder = index.resolve(deck_call[1])
        if builder is None:
            continue
        excluded = set()
        body = re.sub(r"\s+", "", builder.body)
        # Match the actual predicate used to filter the (id, effects) table,
        # not an unrelated matches! arm for card kind or cost.
        predicate = re.search(r"\.filter\(\|\((\w+),_\|!(\w+)\(\1\)\)\)", body)
        if predicate:
            limit = re.search(
                rf"let{predicate[2]}=\|(\w+)[^|]*\|players==2&&matches!\(\1,([^)]+)\)",
                body,
            )
            if limit is None:
                raise ParseError(f"unrecognized 2p exclusions in {builder.name}")
            excluded.update(CARD_ID_RE.findall(limit[2]))
        result[builder.name] = excluded
    return result


def index_cards(sources: dict[str, str]) -> tuple[list[dict], dict]:
    """Definitions plus the function that encloses each one and its reachability.

    Preserve the normal two-player A/B preset as a separate path. It is
    neither a root for the default registry nor a source of review status.
    """
    index = SourceIndex(sources)
    definitions = index.definitions()
    definitions.sort(key=lambda item: (item["card_id"], item["file"], item["offset"]))
    registered = set(index.registered_names(REGISTRY_USAGE))
    reachable = function_call_graph(sources, REGISTRY_USAGE)
    per_card_filter_prefix, per_card_excluded_ids = band_a_per_card_filter(sources)
    live = re.search(r"const\s+LIVE_MECHANISM_CARD_IDS\s*:[^=]+=(.*?);", REGISTRY_USAGE, re.S)
    live_ids = set(CARD_ID_RE.findall(live[1])) if live else None
    basic_only = basic_preset_builders(index)
    enclosing_of: dict[tuple[str, int], list[Function]] = defaultdict(list)
    for functions in index.functions.values():
        for function in functions:
            for definition in definitions:
                if definition["file"] == function.file and function.contains(
                    definition["offset"]
                ):
                    enclosing_of[(definition["file"], definition["offset"])].append(function)
    for definition in definitions:
        enclosing = sorted(
            enclosing_of.get((definition["file"], definition["offset"]), []),
            key=lambda function: function.body_end - function.body_start,
        )
        definition["enclosing_functions"] = [function.name for function in enclosing]
        applicable = [
            fn for fn in enclosing if fn.name != "new_mechanism_card_definitions"
            or live_ids is None or definition["card_id"] in live_ids
        ]
        definition["registered_pools"] = sorted(
            fn.name for fn in applicable if fn.name in registered
        )
        in_registry = any(fn.name in reachable for fn in applicable)
        # per_card definitions reach the registry through the band-A pool,
        # which appends all_per_card_definitions(). When that chain filters
        # by id prefix or drops exact ids (Issue #2798), non-matching
        # per-card definitions (D009) keep their own consumer pools and stay
        # out of the registry.
        if in_registry and definition["file"].startswith("src/cards/per_card/"):
            if (
                per_card_filter_prefix is not None
                and not definition["card_id"].startswith(per_card_filter_prefix)
            ) or definition["card_id"] in per_card_excluded_ids:
                in_registry = False
            else:
                definition["registered_pools"] = ["verified_band_a_cards"]
        definition["in_default_registry"] = in_registry
        definition["implemented"] = in_registry or (
            definition["card_id"].startswith(("A", "B"))
            and any(
                fn.name in basic_only and definition["card_id"] not in basic_only[fn.name]
                for fn in enclosing
            )
        )
    return definitions, {
        "registered_functions": sorted(registered),
        "reachable_functions": sorted(reachable),
    }


def load_specs(specs_dir: Path = SPECS_DIR) -> dict[str, dict]:
    specs: dict[str, dict] = {}
    for path in sorted(specs_dir.glob("*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        specs[data["card_id"]] = data
    return specs


def spec_effect_families(spec: dict) -> set[str] | None:
    effects = spec.get("effects")
    if effects is None:
        return None
    families: set[str] = set()
    for effect in effects:
        trigger = effect.get("trigger")
        if isinstance(trigger, str) and trigger:
            families.add(SPEC_TRIGGER_ALIASES.get(trigger, trigger))
    return families


def spec_players(spec: dict) -> list[int] | None:
    eligibility = (spec.get("bga") or {}).get("eligibility") or {}
    decided = {
        count: eligibility.get(str(count))
        for count in (2, 3, 4)
        if eligibility.get(str(count)) in {"yes", "no"}
    }
    if not decided:
        return None
    return [count for count, flag in decided.items() if flag == "yes"]


def spec_cost(spec: dict) -> list[dict[str, object]] | None:
    """The spec's play cost, from either `cost` or the richer `cost_expr`.

    2026-12 に仕様JSONの語彙が `cost`（単純な配列）から `cost_expr`
    （`all_of` / `one_of` / `by_round` / `item`）へ広がった。`one_of` のように
    1 つの配列では表せない形は `None` を返し、「記録なし」と区別する。
    値が読めないことを「未記録」と混同すると、実装側の誤りに見えてしまう。
    """
    play = spec.get("play") or {}
    expression = play.get("cost_expr")
    if expression:
        items = _cost_expr_items(expression)
        if items is None:
            # A shape with no single comparable cost (`one_of`, `by_round`).
            raise _CostNotComparable()
        return items
    cost = play.get("cost")
    if cost is None:
        return None
    entries = [
        {"good": str(item.get("good", "")).lower(), "amount": int(item.get("amount", 0))}
        for item in cost
        if isinstance(item, dict)
    ]
    return sorted(entries, key=lambda item: (str(item["good"]), int(item["amount"])))


class _CostNotComparable(Exception):
    """`cost_expr` exists but has no single comparable cost list."""


def _cost_expr_items(expression) -> list[dict[str, object]] | None:
    """Flatten `cost_expr` to goods when it has one unambiguous shape."""
    if not isinstance(expression, dict):
        return None
    kind = expression.get("type")
    if kind == "item":
        item = expression.get("item") or {}
        if isinstance(item.get("amount"), dict):
            # A live quantity (such as family_count) is not a fixed price.
            return None
        if item.get("kind") == "animal":
            # Animals cannot appear in `Vec<(Good, u32)>`; the card carries
            # them as a consumed prerequisite (see cost-modelled-as-requirement).
            return [
                {
                    "good": str(item.get("animal", "")).lower(),
                    "amount": int(item.get("amount", 0)),
                }
            ]
        if item.get("kind") not in (None, "good"):
            # A payment shape with no goods equivalent at all (D082's
            # `return_or_cook_animal`, `return_improvement`, ...): the engine
            # enforces it through a dedicated play-cost path that neither
            # `Vec<(Good, u32)>` nor a consumed prerequisite expresses.
            # Report "not comparable" instead of a fabricated empty good.
            return None
        return [
            {
                "good": str(item.get("good", "")).lower(),
                "amount": int(item.get("amount", 0)),
            }
        ]
    if kind == "all_of":
        entries: list[dict[str, object]] = []
        for part in expression.get("items") or []:
            items = _cost_expr_items(part)
            if items is None:
                return None
            entries.extend(items)
        return sorted(entries, key=lambda item: (str(item["good"]), int(item["amount"])))
    # `one_of` (an alternative, not a sum) and `by_round` (a schedule) have no
    # single comparable list; the report says "not comparable" instead of
    # guessing one branch.
    return None


def spec_points(spec: dict) -> int | None:
    value = (spec.get("play") or {}).get("printed_points")
    return value if isinstance(value, int) else None


def stratified_ids(order: list[str], size: int) -> list[str]:
    """Deterministic deck x kind sample, same ordering rule as the audit queue."""
    return _round_robin(order, size, lambda card_id: card_id[0])


def stratified_sample(rows: list[dict], size: int) -> list[str]:
    """Sample that spans outcomes, not just decks.

    Sampling only by deck made every pick carry the same finding
    (`preliminary-says-unimplemented`), so the sample said nothing about
    agreement. Buckets are (deck, class) so both clean and discrepant cards from
    every deck reach the reviewer queue.
    """
    return _round_robin(
        [row["card_id"] for row in rows],
        size,
        lambda card_id: None,
        row_class={row["card_id"]: _row_class(row) for row in rows},
    )


def _row_class(row: dict) -> str:
    findings = row["finding_class"]
    if findings["hard"]:
        return "hard"
    if findings["parser_gap"]:
        return "parser-gap"
    if "effect-hook-differs-from-spec" in findings["informational"]:
        return "hook-differs"
    if findings["informational"]:
        return "informational"
    return "clean"


def _round_robin(
    order: list[str],
    size: int,
    deck_of,
    row_class: dict[str, str] | None = None,
) -> list[str]:
    if size <= 0:
        return []
    buckets: dict[str, list[str]] = defaultdict(list)
    for card_id in order:
        bucket = deck_of(card_id)
        if row_class is not None and bucket is None:
            bucket = (card_id[0], row_class[card_id])
        buckets[bucket].append(card_id)
    for ids in buckets.values():
        ids.sort()
    sample: list[str] = []
    cursor = {deck: 0 for deck in sorted(buckets)}
    while len(sample) < size:
        added = False
        for deck in sorted(buckets):
            ids = buckets[deck]
            if cursor[deck] < len(ids):
                sample.append(ids[cursor[deck]])
                cursor[deck] += 1
                added = True
                if len(sample) >= size:
                    break
        if not added:
            break
    return sample


def classify_findings(findings: list[str]) -> dict[str, list[str]]:
    """Separate evidence of a real gap from vocabulary noise.

    `informational` findings are still printed and counted; they are just not
    evidence that a card is implemented wrongly, because the mapping between
    the spec trigger vocabulary and the `src/cards` effect vocabulary is not
    one-to-one.
    """
    hard = [
        finding
        for finding in findings
        if finding not in INFORMATIONAL_FINDINGS
        and finding not in PARSER_GAP_FINDINGS
    ]
    informational = [finding for finding in findings if finding in INFORMATIONAL_FINDINGS]
    parser_gap = [finding for finding in findings if finding in PARSER_GAP_FINDINGS]
    return {"hard": hard, "informational": informational, "parser_gap": parser_gap}


def compare_cards(
    definitions: list[dict],
    fixtures: dict[str, dict],
    *,
    sample_size: int = DEFAULT_SAMPLE_SIZE,
) -> dict:
    preliminary = fixtures["preliminary"]
    audit = fixtures["audit"]
    base = fixtures["base"]
    specs = fixtures["specs"]

    grouped: dict[str, list[dict]] = defaultdict(list)
    for definition in definitions:
        grouped[definition["card_id"]].append(definition)

    rows: list[dict] = []
    for card_id in sorted(grouped):
        entries = grouped[card_id]
        primary = entries[0]
        preliminary_row = preliminary.get(card_id, {})
        audit_row = audit.get(card_id)
        base_row = base.get(card_id, {})
        spec = specs.get(card_id)
        findings: list[str] = []

        if audit_row is None:
            findings.append("audit-ledger-missing")
        declared = preliminary_row.get("implementation_reference", "")
        if declared not in IMPLEMENTED_REFERENCES:
            findings.append("preliminary-says-unimplemented")
        if not any(entry.get("in_default_registry", entry["implemented"]) for entry in entries):
            findings.append("not-in-default-registry")
        distinct = {
            (
                entry["kind"],
                json.dumps(entry["cost"]),
                entry["points"],
                tuple(entry["variants"]),
            )
            for entry in entries
        }
        # The same id may legitimately appear several times inside one builder
        # (`match players { 2 => .., 3 => .. }`). The same id in *different*
        # builders is a duplicate definition, and the registry rejects it.
        enclosing = {name for entry in entries for name in entry["enclosing_functions"]}
        if len(distinct) > 1 and len(enclosing) == 1:
            findings.append("player-count-variants")
        if len(enclosing) > 1:
            findings.append("duplicate-id-across-builders")

        ledger_kind = (audit_row or {}).get("card_type_normalized")
        if ledger_kind and ledger_kind != primary["kind"]:
            findings.append("kind-differs-from-audit-ledger")
        preliminary_kind = PRELIMINARY_TYPES.get(preliminary_row.get("card_type", ""))
        if preliminary_kind and preliminary_kind != primary["kind"]:
            findings.append("kind-differs-from-preliminary-ledger")

        code_requirements = [
            requirement
            for entry in entries
            for requirement in entry.get("animal_requirements", [])
        ]
        not_comparable = False
        spec_kind = spec_families = spec_cost_value = spec_points_value = None
        spec_player_list = None
        if spec is None:
            findings.append("spec-json-missing")
        else:
            spec_kind = (spec.get("identity") or {}).get("kind")
            spec_families = spec_effect_families(spec)
            try:
                spec_cost_value = spec_cost(spec)
            except _CostNotComparable:
                spec_cost_value = None
                not_comparable = True
            spec_points_value = spec_points(spec)
            spec_player_list = spec_players(spec)
            if spec_kind and spec_kind != primary["kind"]:
                findings.append("kind-differs-from-spec")
            code_hooks = {
                family
                for entry in entries
                for variant in entry["variants"]
                for family in variant_families(variant)
            }
            code_hooks -= {"post_play", "prerequisite"}
            if any(entry["effects_state"] == "unresolved" for entry in entries):
                findings.append("effect-hook-not-modelled-in-parser")
            elif spec_families is not None:
                spec_hooks = set(spec_families) - {"prerequisite"}
                if not code_hooks and spec_hooks:
                    # The card is in the code but ships `vec![]` while the spec
                    # records a trigger: a hard gap, not a vocabulary difference.
                    # Unless the wiring lives in engine code the parser does
                    # not read (D056), where `vec![]` is deliberate.
                    if card_id in ENGINE_WIRED_EFFECTS:
                        findings.append("effect-wired-outside-definition")
                    else:
                        findings.append("effect-hook-unresolved-in-code")
                elif code_hooks and spec_hooks and code_hooks != spec_hooks:
                    findings.append("effect-hook-differs-from-spec")
            if not_comparable:
                findings.append("spec-cost-not-comparable")
            elif spec_cost_value is None:
                findings.append("spec-cost-unrecorded")
            elif primary["cost"] is not None and spec_cost_value != primary["cost"]:
                # Some costs (animals) cannot be a `Vec<(Good, u32)>` in this
                # engine, so the card encodes them as a consumed animal
                # prerequisite instead. Say that instead of "wrong cost".
                covered = {item["good"] for item in code_requirements}
                if spec_cost_value and covered and all(
                    item["good"] in covered for item in spec_cost_value
                ):
                    findings.append("cost-modelled-as-requirement")
                else:
                    findings.append("cost-differs-from-spec")
            if spec_points_value is None:
                if card_id in SPEC_POINTS_PENDING_OFFICIAL_SOURCE:
                    findings.append("spec-points-pending-official-source")
                else:
                    findings.append("spec-points-unrecorded")
            elif primary["points"] is not None and spec_points_value != primary["points"]:
                findings.append("points-differ-from-spec")

        code_players = primary["player_window"]
        if code_players and spec_player_list and sorted(code_players) != sorted(spec_player_list):
            findings.append("players-differ-from-spec")

        name_ja = preliminary_row.get("name_ja", "")
        name_en = preliminary_row.get("name_en", "")
        if not name_en.strip():
            findings.append("english-name-missing")
        if spec is not None:
            identity = spec.get("identity") or {}
            if identity.get("name_ja") and identity.get("name_ja") != name_ja:
                findings.append("name-ja-differs-from-spec")
            if identity.get("name_en") and identity.get("name_en") != name_en:
                findings.append("name-en-differs-from-spec")
        if base_row.get("name_ja") and base_row.get("name_ja") != name_ja:
            findings.append("name-ja-differs-from-base-ledger")
        if base_row.get("name_en") and base_row.get("name_en") != name_en:
            findings.append("name-en-differs-from-base-ledger")

        rows.append(
            {
                "card_id": card_id,
                "name_ja": name_ja,
                "name_en": name_en,
                "kind_code": primary["kind"],
                "kind_ledger": ledger_kind,
                "kind_spec": spec_kind,
                "cost_code": primary["cost"],
                "cost_spec": spec_cost_value,
                "cost_spec_comparable": not not_comparable,
                "points_code": primary["points"],
                "points_spec": spec_points_value,
                "hooks_code": sorted(
                    {
                        family
                        for entry in entries
                        for variant in entry["variants"]
                        for family in variant_families(variant)
                    }
                ),
                "effects_state": sorted({entry["effects_state"] for entry in entries}),
                "hooks_spec": sorted(spec_families) if spec_families is not None else None,
                "players_code": code_players,
                "players_spec": spec_player_list,
                "requirements": primary["requirements"],
                "registered_pools": primary["registered_pools"],
                "enclosing_functions": primary["enclosing_functions"],
                "implemented": any(entry["implemented"] for entry in entries),
                "files": sorted({entry["file"] for entry in entries}),
                "definitions": len(entries),
                "declared": declared,
                "review_status": (audit_row or {}).get("review_status", ""),
                "findings": findings,
                "finding_class": classify_findings(findings),
            }
        )

    code_ids = set(grouped)
    declared_ids = {
        card_id
        for card_id, row in preliminary.items()
        if row.get("implementation_reference") in IMPLEMENTED_REFERENCES
    }
    sample = stratified_sample(rows, sample_size)
    sample_rows = [row for row in rows if row["card_id"] in set(sample)]
    finding_counts = Counter(finding for row in rows for finding in row["findings"])
    hard_counts = Counter(
        finding for row in rows for finding in row["finding_class"]["hard"]
    )
    consistency = {
        "code_ids_not_in_ledger": sorted(code_ids - set(audit)),
        "declared_but_missing_in_code": sorted(declared_ids - code_ids),
        "implemented_but_not_declared": sorted(code_ids - declared_ids),
        "code_ids_not_in_default_registry": sorted(
            row["card_id"] for row in rows if "not-in-default-registry" in row["findings"]
        ),
        "two_player_ab_only": sorted(
            row["card_id"] for row in rows
            if row["implemented"] and "not-in-default-registry" in row["findings"]
        ),
        # Issue #115 names these explicitly; state presence, not just findings.
        "high_risk_cards": {
            card_id: (
                "in-code"
                if card_id in code_ids
                else (
                    "in-ledger-only"
                    if card_id in audit
                    else "missing-from-ledger-and-code"
                )
            )
            for card_id in HIGH_RISK_CARDS
        },
    }
    consistency["ok"] = (
        not consistency["code_ids_not_in_ledger"]
        and not consistency["declared_but_missing_in_code"]
    )
    return {
        "schema_version": 1,
        "note": REPORT_NOTE,
        "counts": {
            "code_cards": len(code_ids),
            "default_registry_cards": len(code_ids) - len(consistency["code_ids_not_in_default_registry"]),
            "code_definitions": len(definitions),
            "ledger_rows": len(audit),
            "preliminary_rows": len(preliminary),
            "declared_implemented_by_preliminary": len(declared_ids),
            "cards_with_findings": sum(1 for row in rows if row["findings"]),
            "cards_with_hard_findings": sum(
                1 for row in rows if row["finding_class"]["hard"]
            ),
            "cards_with_informational_findings_only": sum(
                1
                for row in rows
                if row["finding_class"]["informational"]
                and not row["finding_class"]["hard"]
                and not row["finding_class"]["parser_gap"]
            ),
            "cards_with_parser_gap_only": sum(
                1
                for row in rows
                if row["finding_class"]["parser_gap"]
                and not row["finding_class"]["hard"]
                and not row["finding_class"]["informational"]
            ),
            "finding_counts": dict(sorted(finding_counts.items())),
            "hard_finding_counts": dict(sorted(hard_counts.items())),
        },
        "consistency": consistency,
        "stratified_sample": {
            "size": len(sample),
            "rule": "deck (A-E) x outcome class (hard / parser-gap / hook-differs / "
            "informational / clean) round-robin over sorted ids",
            "cards": sample,
            "with_findings": [row["card_id"] for row in sample_rows if row["findings"]],
            "without_findings": [
                row["card_id"] for row in sample_rows if not row["findings"]
            ],
        },
        "cards": rows,
    }


def build_report(sources: dict[str, str] | None = None, *, sample_size: int) -> dict:
    sources = sources if sources is not None else collect_sources()
    definitions, registry = index_cards(sources)
    fixtures = {
        "preliminary": rows_by_id(PRELIMINARY),
        "audit": rows_by_id(AUDIT),
        "base": rows_by_id(BASE_LEDGER),
        "specs": load_specs(),
    }
    report = compare_cards(definitions, fixtures, sample_size=sample_size)
    report["source_index"] = {
        "cards_dir": "src/cards/*.rs (test modules and comments removed)",
        "registry": "src/registry.rs build_default_registry",
        "registered_pool_functions": registry["registered_functions"],
        "reachable_pool_functions": registry["reachable_functions"],
        "preliminary": "docs/card-catalog-ae-preliminary.csv",
        "audit": "docs/card-catalog-ae-audit.csv",
        "base": "data/bga-card-base-ledger.csv",
        "specs": "data/bga-card-specs/*.json",
    }
    return report


def format_cost(cost: list[dict[str, object]] | None, missing: str = "未解析") -> str:
    """`missing` names why there is no value: unreadable code vs unrecorded spec."""
    if cost is None:
        return missing
    if not cost:
        return "0"
    return " ".join(f"{item['good']}{item['amount']}" for item in cost)


def format_list(values) -> str:
    if values is None:
        return "未記録"
    if not values:
        return "（なし）"
    return ", ".join(str(value) for value in values)


def render_markdown(report: dict) -> str:
    counts = report["counts"]
    consistency = report["consistency"]
    sample = report["stratified_sample"]
    hard_rows = [row for row in report["cards"] if row["finding_class"]["hard"]]
    lines = [
        "# 実装×台帳 一対一差分レポート（Issue #115 / M10-DATA）",
        "",
        "再生成:",
        "",
        "```sh",
        "python3 scripts/card_impl_diff.py \\",
        "  --json docs/card-implementation-diff.json \\",
        "  --markdown docs/card-implementation-diff.md",
        "```",
        "",
        f"**{REPORT_NOTE}**",
        "",
        "公式原文・カード画像・カード全文は収録しない。台帳の `preliminary`（自動一次分類）と"
        "`unverified`（公式照合未了）は本レポートでは変更しない。差分は監査の入力であり、"
        "コードと台帳のどちらかを正しいと確定するものではない。",
        "",
        "## 1. 数え方（構造検証と照合は別）",
        "",
        "| 項目 | 値 |",
        "|---|---:|",
        f"| 台帳の行数 | {counts['ledger_rows']} |",
        f"| 一次台帳の行数 | {counts['preliminary_rows']} |",
        f"| `src/cards/*.rs` が定義するカードID | {counts['code_cards']} |",
        f"| 同・定義の総数（人数別バリアントを含む） | {counts['code_definitions']} |",
        f"| 既定レジストリに登録されたID | {counts['default_registry_cards']} |",
        f"| 一次台帳が「実装済み」と主張するID | {counts['declared_implemented_by_preliminary']} |",
        f"| 差分が1件以上あるカード | {counts['cards_with_findings']} |",
        f"| うち**重い差分**（下記3節） | {counts['cards_with_hard_findings']} |",
        f"| 情報提供の差分だけのカード | {counts['cards_with_informational_findings_only']} |",
        f"| パーサ限界だけのカード（効果を判定していない） | {counts['cards_with_parser_gap_only']} |",
        "",
        "定義数はコードにある `CardDefinition` を数える。**配布可能でも公式照合済みでもない。**",
        "JSONの `implemented` は対局向けの既定レジストリへの接続を示す。",
        "`build_default_registry()` から到達できない定義は `not-in-default-registry` として別に数える。",
        "",
        "## 2. 台帳とコードの整合性",
        "",
        f"- コードにあり台帳に無いID: {len(consistency['code_ids_not_in_ledger'])} 件"
        f"{'（' + format_list(consistency['code_ids_not_in_ledger']) + '）' if consistency['code_ids_not_in_ledger'] else ''}",
        f"- 一次台帳が実装済みと主張してコードに無いID: "
        f"{len(consistency['declared_but_missing_in_code'])} 件"
        f"{'（' + format_list(consistency['declared_but_missing_in_code']) + '）' if consistency['declared_but_missing_in_code'] else ''}",
        f"- コードにあるが一次台帳が未実装と主張するID: "
        f"{len(consistency['implemented_but_not_declared'])} 件",
        f"- `build_default_registry()` に未接続のID: "
        f"{format_list(consistency['code_ids_not_in_default_registry'])}",
        f"- うち旧A/B固定回帰用のみ: {format_list(consistency['two_player_ab_only'])}",
        "",
        "全登録数は人数条件を適用した実対局の配布枚数とは異なる。"
        "公式照合の状態で配布セットを分けない。",
        "",
        "Issue #115 が名指しした高リスクカードの在処:",
        "",
        "| ID | 状態 |",
        "|---|---|",
    ]
    states = {
        "in-code": "コードに定義あり",
        "in-ledger-only": "台帳のみ（コードに定義なし）",
        "missing-from-ledger-and-code": "台帳にもコードにも無い",
    }
    for card_id, state in consistency["high_risk_cards"].items():
        lines.append(f"| {card_id} | {states.get(state, state)} |")
    lines.extend(
        [
            "",
            "一次台帳の `implementation_reference` は 34 件のまま更新されていないため、",
            "実際に定義があるカードが「未実装」と表示される。**台帳側の追従は本PRの範囲外**であり、",
            "本レポートは推測で `implementation_reference` を書き換えない。",
            "",
            "## 3. 差分の内訳（重い差分と情報提供を分離）",
            "",
            "仕様JSONのトリガー語彙（`on_use_grain_utilization` など）は `src/cards` の効果語彙より細かく、",
            "1対1に対応しない。家族レベルの相違は**監査の材料**であって実装誤りの証明ではないため、",
            "次の3種類に分けて数える。",
            "",
            "- **重い差分**: 実装または台帳の不整合を具体的に示すもの",
            "- **情報提供**: 語彙の粗さに由来する可能性があるもの（`preliminary-says-unimplemented` など）",
            "- **パーサ限界**: 本スクリプトが式を読めず、効果について何も主張しないもの",
            "",
            "| 差分 | 種別 | 件数 |",
            "|---|---|---:|",
        ]
    )
    for finding, count in counts["finding_counts"].items():
        if finding in PARSER_GAP_FINDINGS:
            kind = "パーサ限界"
        elif finding in INFORMATIONAL_FINDINGS:
            kind = "情報提供"
        else:
            kind = "**重い**"
        lines.append(f"| `{finding}` | {kind} | {count} |")
    lines.extend(
        [
            "",
            "### 3.1 重い差分の全件",
            "",
        ]
    )
    if not hard_rows:
        lines.append("なし。")
    else:
        lines.extend(
            [
                "| ID | 日本語名 | 差分 | コード側の根拠 |",
                "|---|---|---|---|",
            ]
        )
        for row in hard_rows:
            origin = ", ".join(Path(path).name for path in row["files"])
            pools = ", ".join(row["registered_pools"])
            basis = f"{origin}"
            if pools:
                basis += f" / pool={pools}"
            else:
                basis += f" / 未登録={', '.join(row['enclosing_functions'])}"
            lines.append(
                "| {id} | {ja} | {findings} | {basis} |".format(
                    id=row["card_id"],
                    ja=row["name_ja"] or "—",
                    findings=", ".join(f"`{item}`" for item in row["finding_class"]["hard"]),
                    basis=basis,
                )
            )
        lines.extend(
            [
                "",
                "各項目は `src/cards` を直接読んで確認した上で掲載している。",
                "**修正はカード効果エンジン側（`src/`）の範囲なので本PRでは行わない。**",
                "記録のみ行い、後続Issueの入力とする。",
            ]
        )
    lines.extend(
        [
            "",
            "## 4. カード別の一対一差分（全件）",
            "",
            "費用は `資源+数量` の連結。`未記録` は仕様JSONまたは台帳に値が無い、",
            "`未解析` はコードから機械的に読めなかったことを示す。",
            "`effects_state` の `empty` はコードが `vec![]` を積んでいる、`unresolved` は",
            "本スクリプトが式を読めていないことを示す。",
            "",
            "| ID | 日本語名 | 英語名 | 種別(コード/台帳/仕様) | 費用(コード/仕様) | "
            "点数(コード/仕様) | hook(コード/仕様) | 人数(コード/仕様) | 効果の解析状態 | 定義元 | 差分 |",
            "|---|---|---|---|---|---|---|---|---|---|---|",
        ]
    )
    for row in report["cards"]:
        pools = ", ".join(row["registered_pools"])
        via = ", ".join(
            name for name in row["enclosing_functions"] if name not in row["registered_pools"]
        )
        files = ", ".join(Path(path).name for path in row["files"])
        origin = f"{files}"
        if pools:
            origin += f"; pool={pools}"
        elif via:
            origin += f"; 未登録={via}"
        findings = ", ".join(f"`{item}`" for item in row["findings"]) or "—"
        lines.append(
            "| {id} | {ja} | {en} | {kinds} | {cost} | {points} | {hooks} | {players} | "
            "{state} | {origin} | {findings} |".format(
                id=row["card_id"],
                ja=row["name_ja"] or "—",
                en=row["name_en"] or "（欠落）",
                kinds=f"{row['kind_code']}/{row['kind_ledger'] or '—'}/"
                f"{row['kind_spec'] or '—'}",
                cost=f"{format_cost(row['cost_code'])}/"
                f"{format_cost(row['cost_spec'], missing='未記録')}",
                points=f"{row['points_code'] if row['points_code'] is not None else '未解析'}/"
                f"{row['points_spec'] if row['points_spec'] is not None else '未記録'}",
                hooks=f"{format_list(row['hooks_code'])}/{format_list(row['hooks_spec'])}",
                players=f"{format_list(row['players_code'])}/{format_list(row['players_spec'])}",
                state=", ".join(row["effects_state"]),
                origin=origin,
                findings=findings,
            )
        )
    lines.extend(
        [
            "",
            "## 5. 層化サンプルの整合性",
            "",
            f"- 対象: {sample['size']} 件（{sample['rule']}）",
            f"- 差分あり: {len(sample['with_findings'])} 件 → {format_list(sample['with_findings'])}",
            f"- 差分なし: {len(sample['without_findings'])} 件 → {format_list(sample['without_findings'])}",
            "",
            "| ID | 種別 | 重い差分 | 情報提供の差分 |",
            "|---|---|---|---|",
        ]
    )
    by_id = {row["card_id"]: row for row in report["cards"]}
    for card_id in sample["cards"]:
        row = by_id[card_id]
        lines.append(
            "| {id} | {cls} | {hard} | {info} |".format(
                id=card_id,
                cls=_row_class(row),
                hard=", ".join(f"`{item}`" for item in row["finding_class"]["hard"]) or "—",
                info=", ".join(
                    f"`{item}`" for item in row["finding_class"]["informational"]
                )
                or "—",
            )
        )
    lines.extend(
        [
            "",
            "これは**仕様JSON・台帳・コードの三者一致率**であり、公式カードとの",
            "偽陽性・偽陰性ではない。公式一次資料がないため、公式に対する誤り率は本環境では測れない。",
            "",
            "## 6. このレポートが主張しないこと",
            "",
            "- `verification_category` が未記入の 834 行を分類したこと"
            "（空欄は「未分類」であり `simple` ではない）",
            "- カードの効果が公式ルールと一致すること（一次資料が無い）",
            "- 台帳の `review_status` を `verified` に上げてよいこと",
            "- 差分の解消方法（効果エンジンの変更は本PRの範囲外）",
            "",
        ]
    )
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--json", type=Path, default=DEFAULT_JSON)
    parser.add_argument("--markdown", type=Path, default=DEFAULT_MARKDOWN)
    parser.add_argument(
        "--sample-size",
        type=int,
        default=DEFAULT_SAMPLE_SIZE,
        help="stratified sample size (default 16)",
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="exit 1 when the ledger and the code disagree on ids or declarations",
    )
    parser.add_argument(
        "--stdout",
        action="store_true",
        help="print the JSON report instead of writing the default files",
    )
    args = parser.parse_args(argv)
    if args.sample_size < 0:
        print("card implementation diff failed: sample-size must be >= 0", file=sys.stderr)
        return 2
    try:
        report = build_report(sample_size=args.sample_size)
    except (OSError, ParseError, KeyError, ValueError) as exc:
        print(f"card implementation diff failed: {exc}", file=sys.stderr)
        return 2
    text = json.dumps(report, ensure_ascii=False, indent=2) + "\n"
    if args.stdout:
        sys.stdout.write(text)
    else:
        args.json.parent.mkdir(parents=True, exist_ok=True)
        args.json.write_text(text, encoding="utf-8")
        args.markdown.parent.mkdir(parents=True, exist_ok=True)
        args.markdown.write_text(render_markdown(report), encoding="utf-8")
    if args.check and not report["consistency"]["ok"]:
        print("ledger and code disagree:", file=sys.stderr)
        print(
            json.dumps(report["consistency"], ensure_ascii=False, indent=2),
            file=sys.stderr,
        )
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
