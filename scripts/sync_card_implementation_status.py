#!/usr/bin/env python3
"""Synchronize card implementation_status in the base ledger and spec JSONs.

Mechanically extracts implemented card IDs from the Rust card definitions and
effect handlers:

1. Parses ``pub fn build_default_registry`` in ``src/registry.rs`` to discover
   which card-producer functions are actually registered.
2. Parses every ``pub fn ... -> Vec<CardDefinition>`` under ``src/cards/``
   (after stripping comments and ``#[cfg(test)]`` items/modules) to extract
   each card's ``CardEffect`` variants, including local helper functions,
   closures, and effect-vector variables.
3. Inspects ``src/card_events.rs`` and engine execution modules to verify that
   a card has at least one executable (non-metadata, non-dormant) effect
   handler rather than an empty ``effects`` vector or a no-op stub.
4. Updates ``implementation_status`` in ``data/bga-card-base-ledger.csv`` and
   ``data/bga-card-specs/<ID>.json`` for mechanically decided cards while
   preserving ``tested`` (never downgrading) and verifying zero drift against
   ``scripts/build_bga_card_specs.py``.
5. Leaves ambiguous / non-mechanically-decidable cards (unregistered
   definitions, empty effects, dormant no-op handlers, or specs already marked
   ``in_progress`` whose completeness cannot be verified mechanically) unpromoted
   and prints them in a dedicated report section.

Usage::

    python3 scripts/sync_card_implementation_status.py [--check] [--json]
"""
from __future__ import annotations

import argparse
from collections import Counter
import csv
from dataclasses import dataclass, field
import importlib.util
import json
from pathlib import Path
import re
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
CARD_ID_RE = re.compile(r"^[A-E]\d{3}$")
CARD_ID_LITERAL_RE = re.compile(r'"([A-E]\d{3})"')

# Effect variants that describe play constraints or post-play zone moves rather
# than an executable card effect on their own.
METADATA_ONLY_EFFECTS = frozenset({"Prerequisite", "PostPlayPassLeft", "PendingProbe"})

# Non-card-definition engine modules that execute CardEffect variants outside
# card_events.rs.
ENGINE_EXEC_FILES = (
    "engine.rs",
    "harvest.rs",
    "score.rs",
    "validation.rs",
    "breeding.rs",
    "hooks.rs",
)

# Functions in src/cards/mod.rs that only inspect CardEffect for metadata,
# display labels, or structural sanity checks (not runtime effect execution).
MOD_RS_NON_EXEC_FNS = frozenset(
    {
        "public_tag",
        "effect_kind_label",
        "validate",
        "validate_structure",
        "project_effects_for_players",
    }
)

TRIVIAL_NOOP_BODIES = frozenset(
    {
        "Ok(EffectResult::Resolved)",
        "Ok(())",
        "()",
    }
)

IMPLEMENTED_STATUSES = frozenset({"implemented", "tested"})


@dataclass
class ExtractedCard:
    card_id: str
    registered_fns: list[str] = field(default_factory=list)
    unregistered_fns: list[str] = field(default_factory=list)
    registered_effects: set[str] = field(default_factory=set)
    unregistered_effects: set[str] = field(default_factory=set)
    unresolved_expr: bool = False


def strip_rust_comments(text: str) -> str:
    """Remove // and nested /* ... */ comments while preserving string/char literals."""
    out: list[str] = []
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        # Raw string literal: r"..." or r#"..."#
        if ch == "r" and i + 1 < n and (text[i + 1] == '"' or text[i + 1] == "#"):
            j = i + 1
            hashes = 0
            while j < n and text[j] == "#":
                hashes += 1
                j += 1
            if j < n and text[j] == '"':
                out.append(text[i : j + 1])
                j += 1
                closing = '"' + ("#" * hashes)
                end_idx = text.find(closing, j)
                if end_idx == -1:
                    out.append(text[j:])
                    break
                out.append(text[j : end_idx + len(closing)])
                i = end_idx + len(closing)
                continue
        # Byte/regular string literal
        if ch == '"':
            out.append(ch)
            i += 1
            while i < n:
                c = text[i]
                out.append(c)
                if c == "\\" and i + 1 < n:
                    out.append(text[i + 1])
                    i += 2
                    continue
                i += 1
                if c == '"':
                    break
            continue
        # Char literal (avoid confusing Rust lifetimes like 'a with char literals)
        if ch == "'":
            if i + 2 < n and text[i + 1] == "\\" and i + 3 < n and text[i + 3] == "'":
                out.append(text[i : i + 4])
                i += 4
                continue
            if i + 2 < n and text[i + 1] != "\\" and text[i + 2] == "'":
                out.append(text[i : i + 3])
                i += 3
                continue
        # Line comment
        if ch == "/" and i + 1 < n and text[i + 1] == "/":
            while i < n and text[i] != "\n":
                i += 1
            continue
        # Nested block comment
        if ch == "/" and i + 1 < n and text[i + 1] == "*":
            i += 2
            depth = 1
            while i < n and depth > 0:
                if text[i] == "/" and i + 1 < n and text[i + 1] == "*":
                    depth += 1
                    i += 2
                elif text[i] == "*" and i + 1 < n and text[i + 1] == "/":
                    depth -= 1
                    i += 2
                else:
                    if text[i] == "\n":
                        out.append("\n")
                    i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def extract_balanced(text: str, open_idx: int, open_ch: str, close_ch: str) -> tuple[str, int]:
    """Return (inner_content, index_after_closing_char) for a balanced delimiter."""
    depth = 1
    j = open_idx + 1
    n = len(text)
    while j < n and depth > 0:
        ch = text[j]
        if ch == '"':
            j += 1
            while j < n:
                if text[j] == "\\" and j + 1 < n:
                    j += 2
                    continue
                if text[j] == '"':
                    j += 1
                    break
                j += 1
            continue
        if ch == "'" and j + 2 < n:
            if text[j + 1] == "\\" and j + 3 < n and text[j + 3] == "'":
                j += 4
                continue
            if text[j + 1] != "\\" and text[j + 2] == "'":
                j += 3
                continue
        if ch == open_ch:
            depth += 1
        elif ch == close_ch:
            depth -= 1
        j += 1
    return text[open_idx + 1 : j - 1], j


def strip_cfg_test_items(text: str) -> str:
    """Remove #[cfg(test)] modules and annotated items from comment-free Rust code."""
    out: list[str] = []
    i = 0
    n = len(text)
    cfg_re = re.compile(r"#\[cfg\s*\(\s*test\s*\)\]")
    while i < n:
        m = cfg_re.search(text, i)
        if not m:
            out.append(text[i:])
            break
        out.append(text[i : m.start()])
        j = m.end()
        # Skip whitespace and any stacked attributes #[...]
        while j < n:
            while j < n and text[j].isspace():
                j += 1
            if j < n and text[j : j + 2] == "#[":
                _, j = extract_balanced(text, j + 1, "[", "]")
            else:
                break
        # Advance through the annotated item: ends at matching '}' or ';' or ',' (enum variant)
        while j < n:
            ch = text[j]
            if ch == '"':
                j += 1
                while j < n:
                    if text[j] == "\\" and j + 1 < n:
                        j += 2
                        continue
                    if text[j] == '"':
                        j += 1
                        break
                    j += 1
                continue
            if ch == "{":
                _, j = extract_balanced(text, j, "{", "}")
                # Optional trailing comma for enum variant (e.g. PendingProbe { .. },)
                while j < n and text[j].isspace():
                    j += 1
                if j < n and text[j] == ",":
                    j += 1
                break
            if ch in (";", ","):
                j += 1
                break
            j += 1
        i = j
    return "".join(out)


def clean_rust(text: str) -> str:
    return strip_cfg_test_items(strip_rust_comments(text))


def find_functions(text: str, *, only_pub: bool = False) -> list[tuple[str, str, str, str]]:
    """Return list of (name, params, return_type, body) for fn definitions."""
    results: list[tuple[str, str, str, str]] = []
    prefix = r"pub(?:\([^)]*\))?\s+fn" if only_pub else r"(?:pub(?:\([^)]*\))?\s+)?fn"
    pat = re.compile(rf"\b{prefix}\s+(\w+)\s*(?:<[^>]*>)?\s*\(")
    for m in pat.finditer(text):
        name = m.group(1)
        params, after_params = extract_balanced(text, m.end() - 1, "(", ")")
        k = after_params
        while k < len(text) and text[k] not in "{;":
            k += 1
        if k >= len(text) or text[k] == ";":
            continue
        ret = text[after_params:k].strip()
        if ret.startswith("->"):
            ret = ret[2:].strip()
        body, _ = extract_balanced(text, k, "{", "}")
        results.append((name, params, ret, body))
    return results


def split_top_level_args(text: str) -> list[str]:
    """Split a comma-separated argument list at nesting depth 0."""
    parts: list[str] = []
    buf: list[str] = []
    depth_p = depth_b = depth_s = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '"':
            buf.append(ch)
            i += 1
            while i < n:
                c = text[i]
                buf.append(c)
                if c == "\\" and i + 1 < n:
                    buf.append(text[i + 1])
                    i += 2
                    continue
                i += 1
                if c == '"':
                    break
            continue
        if ch == "(":
            depth_p += 1
        elif ch == ")":
            depth_p -= 1
        elif ch == "{":
            depth_b += 1
        elif ch == "}":
            depth_b -= 1
        elif ch == "[":
            depth_s += 1
        elif ch == "]":
            depth_s -= 1
        elif ch == "," and depth_p == 0 and depth_b == 0 and depth_s == 0:
            parts.append("".join(buf).strip())
            buf = []
            i += 1
            continue
        buf.append(ch)
        i += 1
    tail = "".join(buf).strip()
    if tail:
        parts.append(tail)
    return parts


def extract_registered_functions(src_dir: Path, producer_bodies: dict[str, str]) -> set[str]:
    """Return producer function names transitively registered in build_default_registry()."""
    registry_path = src_dir / "registry.rs"
    reg_clean = clean_rust(registry_path.read_text(encoding="utf-8"))
    reg_fns = {name: body for name, _, _, body in find_functions(reg_clean, only_pub=True)}
    if "build_default_registry" not in reg_fns:
        raise RuntimeError(f"build_default_registry not found in {registry_path}")
    body = reg_fns["build_default_registry"]
    direct = set(re.findall(r"crate::cards::(\w+)\s*\(", body))
    # Follow transitive producer calls inside src/cards/
    registered = set(direct)
    queue = list(direct)
    while queue:
        fn_name = queue.pop()
        fn_body = producer_bodies.get(fn_name, "")
        for candidate in producer_bodies:
            if candidate not in registered and re.search(rf"\b{candidate}\s*\(", fn_body):
                registered.add(candidate)
                queue.append(candidate)
    return registered


def _effects_from_expr(
    expr: str,
    local_effect_helpers: dict[str, set[str]],
    local_var_effects: dict[str, set[str]],
) -> set[str]:
    effs = set(re.findall(r"CardEffect::(\w+)", expr))
    for hname, heffs in local_effect_helpers.items():
        if re.search(rf"\b{hname}\s*\(", expr):
            effs.update(heffs)
    for vname, veffs in local_var_effects.items():
        if re.search(rf"\b{vname}\b", expr):
            effs.update(veffs)
    return effs


def _extract_field_value(struct_body: str, field_name: str) -> str | None:
    """Extract the value expression for `<field_name>: <expr>` in a Rust struct literal."""
    m = re.search(rf"\b{field_name}\s*:", struct_body)
    if not m:
        return None
    # Scan from m.end() to top-level ',' or end of struct_body
    pos = m.end()
    depth_p = depth_b = depth_s = 0
    n = len(struct_body)
    while pos < n:
        ch = struct_body[pos]
        if ch == '"':
            pos += 1
            while pos < n:
                if struct_body[pos] == "\\" and pos + 1 < n:
                    pos += 2
                    continue
                if struct_body[pos] == '"':
                    pos += 1
                    break
                pos += 1
            continue
        if ch == "(":
            depth_p += 1
        elif ch == ")":
            depth_p -= 1
        elif ch == "{":
            depth_b += 1
        elif ch == "}":
            depth_b -= 1
        elif ch == "[":
            depth_s += 1
        elif ch == "]":
            depth_s -= 1
        elif ch == "," and depth_p == 0 and depth_b == 0 and depth_s == 0:
            break
        pos += 1
    return struct_body[m.end() : pos].strip()


def parse_cards_in_producer(fn_name: str, body: str) -> tuple[dict[str, tuple[set[str], bool]], set[str]]:
    """Extract card_id -> (effect_variants, unresolved_expr) from one producer body.

    Also returns any unparsed card-ID string literals that appeared outside
    known query patterns so callers can flag them as undetermined.
    """
    local_effect_helpers: dict[str, set[str]] = {}
    local_card_helpers: dict[str, set[str]] = {}

    for hname, _hparams, hret, hbody in find_functions(body, only_pub=False):
        if hret == "CardEffect":
            local_effect_helpers[hname] = set(re.findall(r"CardEffect::(\w+)", hbody))
        elif hret == "CardDefinition":
            local_card_helpers[hname] = set(re.findall(r"CardEffect::(\w+)", hbody))

    # Closures: `let gain = |...| CardEffect::...;` or `let minor = |...| CardDefinition { ... };`
    for m in re.finditer(r"\blet\s+(\w+)\s*=\s*\|[^|]*\|\s*(?:->\s*[^{]+\s*)?", body):
        cname = m.group(1)
        pos = m.end()
        while pos < len(body) and body[pos].isspace():
            pos += 1
        if pos < len(body) and body[pos] == "{":
            cbody, _ = extract_balanced(body, pos, "{", "}")
        else:
            semi = body.find(";", pos)
            cbody = body[pos:semi] if semi != -1 else body[pos:]
        if "CardDefinition" in cbody:
            local_card_helpers[cname] = set(re.findall(r"CardEffect::(\w+)", cbody))
        elif "CardEffect::" in cbody:
            local_effect_helpers[cname] = set(re.findall(r"CardEffect::(\w+)", cbody))

    # Local effect-vector bindings (e.g., `let mut geologist = vec![gain(...), ...]; geologist.push(...)`)
    local_var_effects: dict[str, set[str]] = {}
    for m in re.finditer(r"\blet\s+(?:mut\s+)?(\w+)\s*(?::[^=]+)?=\s*", body):
        vname = m.group(1)
        if vname in local_effect_helpers or vname in local_card_helpers:
            continue
        # Skip `let mut cards = vec![...]` containing CardDefinition
        pos = m.end()
        # Scan to top-level ';'
        depth_p = depth_b = depth_s = 0
        j = pos
        while j < len(body):
            ch = body[j]
            if ch == '"':
                j += 1
                while j < len(body):
                    if body[j] == "\\" and j + 1 < len(body):
                        j += 2
                        continue
                    if body[j] == '"':
                        j += 1
                        break
                    j += 1
                continue
            if ch == "(":
                depth_p += 1
            elif ch == ")":
                depth_p -= 1
            elif ch == "{":
                depth_b += 1
            elif ch == "}":
                depth_b -= 1
            elif ch == "[":
                depth_s += 1
            elif ch == "]":
                depth_s -= 1
            elif ch == ";" and depth_p == 0 and depth_b == 0 and depth_s == 0:
                break
            j += 1
        rhs = body[pos:j]
        if "CardDefinition" in rhs or CARD_ID_LITERAL_RE.search(rhs):
            continue
        effs = _effects_from_expr(rhs, local_effect_helpers, {})
        if effs:
            local_var_effects.setdefault(vname, set()).update(effs)

    # Also capture `<var>.push(...)` / `<var>.extend(...)` on those local effect vectors
    for vname in list(local_var_effects):
        for m in re.finditer(rf"\b{vname}\.(?:push|extend)\s*\(", body):
            arg, _ = extract_balanced(body, m.end() - 1, "(", ")")
            local_var_effects[vname].update(
                _effects_from_expr(arg, local_effect_helpers, local_var_effects)
            )

    cards: dict[str, tuple[set[str], bool]] = {}

    def record_card(cid: str, effs: set[str], unresolved: bool) -> None:
        if cid in cards:
            prev_effs, prev_unres = cards[cid]
            cards[cid] = (prev_effs | effs, prev_unres or unresolved)
        else:
            cards[cid] = (set(effs), unresolved)

    # 1. Explicit `CardDefinition { ... }` literals
    for m in re.finditer(r"\bCardDefinition\s*\{", body):
        block, _ = extract_balanced(body, m.end() - 1, "{", "}")
        id_m = re.search(r'\bid\s*:\s*"([A-E]\d{3})"', block)
        if not id_m:
            continue
        cid = id_m.group(1)
        effects_expr = _extract_field_value(block, "effects")
        if effects_expr is None:
            record_card(cid, set(), True)
            continue
        effs = _effects_from_expr(effects_expr, local_effect_helpers, local_var_effects)
        is_explicit_empty = re.fullmatch(r"vec!\s*\[\s*\]|Vec::new\(\)", effects_expr) is not None
        unresolved = (not effs) and (not is_explicit_empty)
        record_card(cid, effs, unresolved)

    # 2. Local CardDefinition helper calls (e.g. `card("D062", ...)`, `scoring("A032", ...)`)
    for hname, heffs in local_card_helpers.items():
        for m in re.finditer(rf"\b{hname}\s*\(", body):
            prefix = body[max(0, m.start() - 6) : m.start()]
            if re.search(r"\bfn\s+$", prefix):
                continue
            args_raw, _ = extract_balanced(body, m.end() - 1, "(", ")")
            args = split_top_level_args(args_raw)
            if not args:
                continue
            id_m = re.fullmatch(r'"([A-E]\d{3})"(?:\.(?:to_owned|into)\(\))?', args[0])
            if not id_m:
                continue
            cid = id_m.group(1)
            effs = set(heffs)
            for arg in args[1:]:
                effs.update(_effects_from_expr(arg, local_effect_helpers, local_var_effects))
            has_explicit_empty = any(
                re.fullmatch(r"vec!\s*\[\s*\]|Vec::new\(\)", arg) for arg in args[1:]
            )
            unresolved = (not effs) and (not has_explicit_empty)
            record_card(cid, effs, unresolved)

    # 3. Post-construction mutations such as:
    #    if let Some(card) = cards.iter_mut().find(|card| card.id == "A038") { card.effects.push(...); }
    for m in re.finditer(r'find\s*\(\s*\|[^|]*\|\s*[^)]*==\s*"([A-E]\d{3})"\s*\)\s*\{', body):
        cid = m.group(1)
        mut_block, _ = extract_balanced(body, m.end() - 1, "{", "}")
        if cid in cards:
            effs, unres = cards[cid]
            effs.update(_effects_from_expr(mut_block, local_effect_helpers, local_var_effects))
            cards[cid] = (effs, unres)

    # 4. Sanity check for any card ID literal inside the producer body not accounted for
    all_ids = set(CARD_ID_LITERAL_RE.findall(body))
    # Exclude `.id == "X"` / `.id != "X"` filter/find predicates referencing an already-parsed card
    unparsed = all_ids - set(cards.keys())
    return cards, unparsed


def extract_all_cards(src_dir: Path) -> tuple[dict[str, ExtractedCard], dict[str, set[str]]]:
    """Extract all CardDefinitions from src/cards/*.rs and tag registry membership."""
    cards_dir = src_dir / "cards"
    producer_bodies: dict[str, str] = {}
    for rs_path in sorted(cards_dir.glob("*.rs")):
        clean = clean_rust(rs_path.read_text(encoding="utf-8"))
        for name, _params, ret, body in find_functions(clean, only_pub=True):
            if "Vec<CardDefinition>" in ret:
                producer_bodies[name] = body

    registered_fns = extract_registered_functions(src_dir, producer_bodies)
    extracted: dict[str, ExtractedCard] = {}
    unparsed_by_fn: dict[str, set[str]] = {}

    for fn_name, body in sorted(producer_bodies.items()):
        parsed, unparsed = parse_cards_in_producer(fn_name, body)
        if unparsed:
            unparsed_by_fn[fn_name] = unparsed
        is_reg = fn_name in registered_fns
        for cid, (effs, unresolved) in parsed.items():
            entry = extracted.setdefault(cid, ExtractedCard(card_id=cid))
            if is_reg:
                if fn_name not in entry.registered_fns:
                    entry.registered_fns.append(fn_name)
                entry.registered_effects.update(effs)
            else:
                if fn_name not in entry.unregistered_fns:
                    entry.unregistered_fns.append(fn_name)
                entry.unregistered_effects.update(effs)
            if unresolved:
                entry.unresolved_expr = True

    return extracted, unparsed_by_fn


def analyze_effect_handlers(src_dir: Path) -> tuple[set[str], set[str], dict[str, list[str]]]:
    """Mechanically classify CardEffect variants into active vs dormant/unhandled.

    Returns (active_variants, dormant_or_unhandled_variants, dormant_handler_map).
    """
    mod_clean = clean_rust((src_dir / "cards" / "mod.rs").read_text(encoding="utf-8"))
    enum_m = re.search(r"\bpub\s+enum\s+CardEffect\s*\{", mod_clean)
    if not enum_m:
        raise RuntimeError("pub enum CardEffect not found in src/cards/mod.rs")
    enum_body, enum_end = extract_balanced(mod_clean, enum_m.end() - 1, "{", "}")

    # Collect top-level variant names from CardEffect enum
    all_variants: set[str] = set()
    depth = 0
    for line in enum_body.splitlines():
        s = line.strip()
        if depth == 0 and s and not s.startswith("#["):
            vm = re.match(r"^([A-Z]\w*)", s)
            if vm:
                all_variants.add(vm.group(1))
        depth += s.count("{") - s.count("}")

    # 1. Inspect src/card_events.rs (and its post-split submodules) for no-op
    # handlers and CardEffect -> handler bindings. Handler functions moved
    # into src/card_events/*.rs by the #1101 split must be visible here,
    # otherwise calls to them look like opaque inline execution and dormant
    # no-op handlers are misclassified as active. Test modules are excluded:
    # assertions over CardEffect patterns are not effect execution.
    ce_fns: dict[str, str] = {}
    ce_paths = [src_dir / "card_events.rs"]
    ce_dir = src_dir / "card_events"
    if ce_dir.is_dir():
        ce_paths.extend(
            p for p in sorted(ce_dir.glob("*.rs")) if p.name != "tests.rs"
        )
    for ce_path in ce_paths:
        ce_clean = clean_rust(ce_path.read_text(encoding="utf-8"))
        for name, _, _, body in find_functions(ce_clean, only_pub=False):
            ce_fns.setdefault(name, body)
    noop_fns = {
        name
        for name, body in ce_fns.items()
        if re.sub(r"\s+", " ", body.strip()) in TRIVIAL_NOOP_BODIES
    }

    variant_handlers: dict[str, set[str]] = {}
    variant_inline_exec: set[str] = set()
    # Look inside execute/dispatch functions in card_events.rs (excluding phase/condition metadata fns)
    ce_non_exec_fns = {"effect_phase", "effect_condition_holds"}
    for fn_name, fn_body in ce_fns.items():
        if fn_name in ce_non_exec_fns:
            continue
        for m in re.finditer(r"CardEffect::(\w+)", fn_body):
            variant = m.group(1)
            pos = m.end()
            while pos < len(fn_body) and fn_body[pos].isspace():
                pos += 1
            if pos < len(fn_body) and fn_body[pos] == "{":
                _, pos = extract_balanced(fn_body, pos, "{", "}")
            elif pos < len(fn_body) and fn_body[pos] == "(":
                _, pos = extract_balanced(fn_body, pos, "(", ")")
            while pos < len(fn_body) and fn_body[pos].isspace():
                pos += 1
            if fn_body[pos : pos + 2] != "=>":
                # May be part of an `|` pattern or `if let CardEffect::...`
                # If inside an `if let` or `matches!` inside an exec helper, check conservatively:
                before = fn_body[max(0, m.start() - 25) : m.start()]
                if "if let " in before or "while let " in before:
                    variant_inline_exec.add(variant)
                continue
            pos += 2
            while pos < len(fn_body) and fn_body[pos].isspace():
                pos += 1
            if pos < len(fn_body) and fn_body[pos] == "{":
                arm_body, _ = extract_balanced(fn_body, pos, "{", "}")
                arm_compact = re.sub(r"\s+", " ", arm_body.strip())
            else:
                # Read up to next ',' at depth 0
                arm_compact = _read_match_expr(fn_body, pos)
            if arm_compact in TRIVIAL_NOOP_BODIES or arm_compact.startswith("panic!("):
                continue
            # Check if the arm is a simple call to a function in card_events.rs
            call_m = re.fullmatch(r"(\w+)\s*\(.*\)\??", arm_compact)
            if call_m and call_m.group(1) in ce_fns:
                variant_handlers.setdefault(variant, set()).add(call_m.group(1))
            else:
                variant_inline_exec.add(variant)

    # 2. Check other engine execution modules (and execution functions in src/cards/mod.rs)
    other_exec_variants: set[str] = set()
    for fname in ENGINE_EXEC_FILES:
        path = src_dir / fname
        if not path.exists():
            continue
        cleaned = clean_rust(path.read_text(encoding="utf-8"))
        other_exec_variants.update(re.findall(r"CardEffect::(\w+)", cleaned))

    mod_without_enum = mod_clean[: enum_m.start()] + mod_clean[enum_end:]
    for fn_name, _params, _ret, fn_body in find_functions(mod_without_enum, only_pub=False):
        if fn_name in MOD_RS_NON_EXEC_FNS:
            continue
        other_exec_variants.update(re.findall(r"CardEffect::(\w+)", fn_body))

    active_variants: set[str] = set()
    dormant_or_unhandled: set[str] = set()
    dormant_handler_map: dict[str, list[str]] = {}

    for variant in sorted(all_variants - METADATA_ONLY_EFFECTS):
        handlers = variant_handlers.get(variant, set())
        non_noop_handlers = handlers - noop_fns
        has_active_ce = bool(non_noop_handlers) or (variant in variant_inline_exec)
        has_other_exec = variant in other_exec_variants
        if has_active_ce or has_other_exec:
            active_variants.add(variant)
        else:
            dormant_or_unhandled.add(variant)
            dormant_handler_map[variant] = sorted(handlers)

    return active_variants, dormant_or_unhandled, dormant_handler_map


def _read_match_expr(text: str, start: int) -> str:
    """Read a non-block match arm RHS expression up to its terminating comma."""
    pos = start
    n = len(text)
    depth_p = depth_b = depth_s = 0
    while pos < n:
        ch = text[pos]
        if ch == '"':
            pos += 1
            while pos < n:
                if text[pos] == "\\" and pos + 1 < n:
                    pos += 2
                    continue
                if text[pos] == '"':
                    pos += 1
                    break
                pos += 1
            continue
        if ch == "(":
            depth_p += 1
        elif ch == ")":
            depth_p -= 1
        elif ch == "{":
            depth_b += 1
        elif ch == "}":
            if depth_b == 0:
                break
            depth_b -= 1
        elif ch == "[":
            depth_s += 1
        elif ch == "]":
            depth_s -= 1
        elif ch == "," and depth_p == 0 and depth_b == 0 and depth_s == 0:
            break
        pos += 1
    return re.sub(r"\s+", " ", text[start:pos].strip())


def load_builder_module(builder_path: Path):
    if not builder_path.exists():
        return None
    spec = importlib.util.spec_from_file_location("build_bga_card_specs", builder_path)
    if spec is None or spec.loader is None:
        return None
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def sync_implementation_status(
    root: Path = ROOT,
    *,
    check_only: bool = False,
) -> dict[str, Any]:
    src_dir = root / "src"
    base_path = root / "data" / "bga-card-base-ledger.csv"
    specs_dir = root / "data" / "bga-card-specs"
    builder_path = root / "scripts" / "build_bga_card_specs.py"

    extracted, unparsed_by_fn = extract_all_cards(src_dir)
    active_variants, dormant_variants, dormant_handlers = analyze_effect_handlers(src_dir)

    with base_path.open(encoding="utf-8-sig", newline="") as handle:
        reader = csv.DictReader(handle)
        fieldnames = list(reader.fieldnames or [])
        rows = list(reader)
    if "implementation_status" not in fieldnames:
        raise RuntimeError(f"{base_path}: missing 'implementation_status' column")

    builder = load_builder_module(builder_path)
    builder_cards = set(builder.CARDS.keys()) if builder is not None else set()

    # Load all existing spec JSONs
    spec_docs: dict[str, dict[str, Any]] = {}
    spec_paths: dict[str, Path] = {}
    for sp in sorted(specs_dir.glob("*.json")):
        doc = json.loads(sp.read_text(encoding="utf-8"))
        cid = doc["card_id"]
        spec_docs[cid] = doc
        spec_paths[cid] = sp

    ledger_before = Counter(r["implementation_status"] for r in rows)
    spec_before = Counter(
        doc["review"].get("implementation_status", "not_started")
        for doc in spec_docs.values()
    )

    changed_cards: list[dict[str, Any]] = []
    undetermined_cards: list[dict[str, Any]] = []
    extracted_implemented_ids: list[str] = []

    unparsed_ids: set[str] = set()
    for ids in unparsed_by_fn.values():
        unparsed_ids.update(ids)

    row_by_id = {row["card_id"]: row for row in rows}
    ledger_dirty = False
    specs_to_write: list[tuple[Path, dict[str, Any]]] = []

    for row in rows:
        cid = row["card_id"]
        old_ledger = row["implementation_status"]
        spec_doc = spec_docs.get(cid)
        old_spec = (
            spec_doc["review"].get("implementation_status", "not_started")
            if spec_doc is not None
            else None
        )
        info = extracted.get(cid)

        if cid in unparsed_ids:
            undetermined_cards.append(
                {
                    "card_id": cid,
                    "reason": "unparseable_definition",
                    "detail": "card ID literal appeared in a card producer function outside recognized CardDefinition syntax",
                    "ledger_status": old_ledger,
                    "spec_status": old_spec,
                }
            )
            continue

        if info is None:
            # Not defined in src/cards/*.rs at all
            if old_ledger != "not_started" or (old_spec is not None and old_spec != "not_started"):
                undetermined_cards.append(
                    {
                        "card_id": cid,
                        "reason": "status_without_definition",
                        "detail": "marked non-not_started in ledger/spec, but no CardDefinition exists in src/cards/",
                        "ledger_status": old_ledger,
                        "spec_status": old_spec,
                    }
                )
            continue

        if info.unresolved_expr:
            undetermined_cards.append(
                {
                    "card_id": cid,
                    "reason": "unparseable_effects",
                    "detail": f"effects expression could not be resolved statically in {info.registered_fns or info.unregistered_fns}",
                    "ledger_status": old_ledger,
                    "spec_status": old_spec,
                }
            )
            continue

        if not info.registered_fns:
            # Defined in src/cards/ but not registered in build_default_registry()
            real_unreg = sorted(info.unregistered_effects - METADATA_ONLY_EFFECTS)
            undetermined_cards.append(
                {
                    "card_id": cid,
                    "reason": "defined_but_not_registered",
                    "detail": (
                        f"defined in {', '.join(info.unregistered_fns)} with effect(s) {real_unreg}, "
                        "but not registered in build_default_registry()"
                    ),
                    "ledger_status": old_ledger,
                    "spec_status": old_spec,
                }
            )
            continue

        # Card IS registered in build_default_registry()
        real_effects = info.registered_effects - METADATA_ONLY_EFFECTS
        if not real_effects:
            undetermined_cards.append(
                {
                    "card_id": cid,
                    "reason": "registered_without_effects",
                    "detail": (
                        f"registered via {', '.join(info.registered_fns)}, "
                        "but has no executable CardEffect (effects is empty or metadata-only)"
                    ),
                    "ledger_status": old_ledger,
                    "spec_status": old_spec,
                }
            )
            continue

        active_card_effects = real_effects & active_variants
        if not active_card_effects:
            dormant_list = sorted(real_effects)
            handler_details = {
                v: dormant_handlers.get(v, []) for v in dormant_list
            }
            undetermined_cards.append(
                {
                    "card_id": cid,
                    "reason": "registered_but_dormant_handler",
                    "detail": (
                        f"registered via {', '.join(info.registered_fns)}, "
                        f"but all CardEffect variant(s) are dormant no-ops: {handler_details}"
                    ),
                    "ledger_status": old_ledger,
                    "spec_status": old_spec,
                }
            )
            continue

        # Card IS registered AND has at least one active effect handler!
        extracted_implemented_ids.append(cid)

        # Determine target status without clobbering `tested` or falsely promoting `in_progress`
        if old_spec == "tested" or old_ledger == "tested":
            target_status = "tested"
        elif old_spec == "in_progress" or old_ledger == "in_progress":
            # Cannot mechanically verify whether all printed effects of an in_progress
            # card are finished (e.g. C059/D012 are genuinely partial). Preserve
            # `in_progress`, align ledger if still `not_started`, and report for review.
            target_status = "in_progress"
            undetermined_cards.append(
                {
                    "card_id": cid,
                    "reason": "existing_in_progress",
                    "detail": (
                        f"registered via {', '.join(info.registered_fns)} with active effect(s) "
                        f"{sorted(active_card_effects)}, but marked in_progress; cannot mechanically "
                        "confirm whether all printed effects are complete"
                    ),
                    "ledger_status": target_status,
                    "spec_status": target_status if spec_doc is not None else None,
                }
            )
        else:
            target_status = "implemented"

        new_ledger = target_status
        new_spec = target_status if spec_doc is not None else None

        if old_ledger != new_ledger or (spec_doc is not None and old_spec != new_spec):
            changed_cards.append(
                {
                    "card_id": cid,
                    "ledger_before": old_ledger,
                    "ledger_after": new_ledger,
                    "spec_before": old_spec,
                    "spec_after": new_spec,
                    "builder_managed": cid in builder_cards,
                }
            )
        if old_ledger != new_ledger:
            row["implementation_status"] = new_ledger
            ledger_dirty = True
        if spec_doc is not None and old_spec != new_spec:
            spec_doc["review"]["implementation_status"] = new_spec
            specs_to_write.append((spec_paths[cid], spec_doc))

    # Verify builder consistency before writing (fail closed if builder would drift)
    builder_mismatches: list[dict[str, Any]] = []
    if builder is not None:
        for cid in sorted(builder.CARDS):
            row = row_by_id.get(cid)
            spec_doc = spec_docs.get(cid)
            if row is None or spec_doc is None:
                continue
            built = builder.build_spec(row)
            built_status = built["review"].get("implementation_status", "not_started")
            synced_status = spec_doc["review"].get("implementation_status", "not_started")
            if built_status != synced_status:
                builder_mismatches.append(
                    {
                        "card_id": cid,
                        "builder_status": built_status,
                        "synced_spec_status": synced_status,
                        "ledger_status": row["implementation_status"],
                    }
                )

    files_written = 0
    if not check_only and not builder_mismatches:
        if ledger_dirty:
            with base_path.open("w", encoding="utf-8-sig", newline="") as handle:
                writer = csv.DictWriter(handle, fieldnames=fieldnames, lineterminator="\n")
                writer.writeheader()
                writer.writerows(rows)
            files_written += 1
        for sp, doc in specs_to_write:
            sp.write_text(
                json.dumps(doc, ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )
            files_written += 1

    ledger_after = Counter(r["implementation_status"] for r in rows)
    spec_after = Counter(
        doc["review"].get("implementation_status", "not_started")
        for doc in spec_docs.values()
    )

    def _impl_total(counts: Counter[str]) -> int:
        return sum(counts.get(s, 0) for s in IMPLEMENTED_STATUSES)

    return {
        "check_only": check_only,
        "total_cards": len(rows),
        "extracted_active_registered": len(extracted_implemented_ids),
        "dormant_effect_variants": sorted(dormant_variants),
        "ledger": {
            "before": dict(sorted(ledger_before.items())),
            "after": dict(sorted(ledger_after.items())),
            "implemented_total_before": _impl_total(ledger_before),
            "implemented_total_after": _impl_total(ledger_after),
        },
        "specs": {
            "before": dict(sorted(spec_before.items())),
            "after": dict(sorted(spec_after.items())),
            "implemented_total_before": _impl_total(spec_before),
            "implemented_total_after": _impl_total(spec_after),
        },
        "changed_count": len(changed_cards),
        "changed_cards": changed_cards,
        "undetermined_count": len(undetermined_cards),
        "undetermined_cards": undetermined_cards,
        "builder_mismatches": builder_mismatches,
        "files_written": files_written,
    }


def format_report(report: dict[str, Any]) -> str:
    lines: list[str] = []
    mode = "CHECK (dry-run)" if report["check_only"] else "SYNC"
    lines.append(f"=== Card Implementation Status {mode} ===")
    lines.append(
        f"Extracted active registered cards: {report['extracted_active_registered']} / {report['total_cards']}"
    )
    led = report["ledger"]
    spc = report["specs"]
    lines.append(
        f"Ledger (data/bga-card-base-ledger.csv): "
        f"{led['implemented_total_before']} -> {led['implemented_total_after']} implemented+tested "
        f"(before={led['before']}, after={led['after']})"
    )
    lines.append(
        f"Specs  (data/bga-card-specs/*.json):    "
        f"{spc['implemented_total_before']} -> {spc['implemented_total_after']} implemented+tested "
        f"(before={spc['before']}, after={spc['after']})"
    )
    lines.append(f"Files written: {report['files_written']}")

    changed = report["changed_cards"]
    lines.append(f"\nChanged cards ({len(changed)}):")
    if not changed:
        lines.append("  (none)")
    else:
        for item in changed:
            btag = " [builder]" if item["builder_managed"] else ""
            lines.append(
                f"  {item['card_id']}: ledger {item['ledger_before']} -> {item['ledger_after']}, "
                f"spec {item['spec_before']} -> {item['spec_after']}{btag}"
            )

    undet = report["undetermined_cards"]
    lines.append(f"\nUndetermined / manual-review cards ({len(undet)}):")
    if not undet:
        lines.append("  (none)")
    else:
        by_reason: dict[str, list[dict[str, Any]]] = {}
        for item in undet:
            by_reason.setdefault(item["reason"], []).append(item)
        for reason, items in sorted(by_reason.items()):
            ids_csv = ", ".join(x["card_id"] for x in items)
            lines.append(f"  [{reason}] ({len(items)}): {ids_csv}")
            for x in items:
                lines.append(
                    f"    - {x['card_id']} (ledger={x['ledger_status']}, spec={x['spec_status']}): {x['detail']}"
                )

    mismatches = report["builder_mismatches"]
    if mismatches:
        lines.append(f"\nERROR: Builder mismatches ({len(mismatches)}):")
        for m in mismatches:
            lines.append(f"  - {m}")
    else:
        lines.append("\nBuilder consistency: OK (0 mismatches)")

    return "\n".join(lines) + "\n"


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Sync implementation_status in bga-card-base-ledger.csv and bga-card-specs/*.json."
    )
    parser.add_argument(
        "--check",
        action="store_true",
        help="Report differences without modifying any files.",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit the full report as JSON instead of human-readable text.",
    )
    args = parser.parse_args(argv)

    report = sync_implementation_status(ROOT, check_only=args.check)
    if args.json:
        sys.stdout.write(json.dumps(report, ensure_ascii=False, indent=2) + "\n")
    else:
        sys.stdout.write(format_report(report))

    if report["builder_mismatches"]:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
