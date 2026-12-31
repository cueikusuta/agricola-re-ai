#!/usr/bin/env python3
"""Analyze implemented cards and unimplemented BGA spec unlock priorities.

Stdlib-only helper for card implementation planning.

It mechanically extracts implemented card IDs (``[A-E]\\d{3}``) from production
code in ``src/cards/**/*.rs`` (excluding all ``#[cfg(test)]`` items/blocks and
comments), cross-references them against ``data/bga-card-specs/*.json``, and
reports:

* count of implemented cards;
* count and sorted IDs of Lane-B ready cards (``review.status == "bga_checked"``
  and expressible using only the currently supported engine vocabulary);
* rankings of unimplemented ``trigger`` / ``predicate`` / ``operation`` /
  ``other.kind`` vocabulary items by total impacted cards and solo-unlock count
  (cards blocked solely by that one missing vocabulary item).

Usage:
    python3 scripts/analyze_card_unlocks.py
    python3 scripts/analyze_card_unlocks.py --json
    python3 scripts/analyze_card_unlocks.py --top 25
"""
from __future__ import annotations

import argparse
from collections import Counter, defaultdict
from functools import lru_cache
import json
from pathlib import Path, PurePosixPath
import re
import sys
from typing import Any

ROOT = Path(__file__).resolve().parents[1]
DEFAULT_CARDS_RS = ROOT / "src" / "cards"
DEFAULT_SPECS_DIR = ROOT / "data" / "bga-card-specs"

CARD_ID_LITERAL_RE = re.compile(r'"([A-E]\d{3})"')
RAW_STRING_START_RE = re.compile(r'r(#*)"')

# Synonym trigger normalization.
TRIGGER_ALIASES: dict[str, str] = {
    "ongoing": "passive",
    "end_game_scoring": "end_scoring",
    "scoring": "end_scoring",
    "on_action_use": "after_worker_space",
    "on_action_space_use": "after_worker_space",
    "on_action_space_used": "after_worker_space",
    "returning_home_phase": "round_end",
}

# Vocabulary currently supported by reusable CardEffect / PassiveRule /
# HarvestFieldRule / CardRequirement / ScoreBonusRule variants in src/cards.rs.
SUPPORTED_TRIGGERS: frozenset[str] = frozenset(
    {
        "on_play",
        "after_worker_space",
        "passive",
        "round_start",
        "work_phase_start",
        "end_scoring",
        "harvest_field_phase",
        "harvest_feeding",
        "after_harvest",
        "after_occupation",
        "after_improvement",
        "after_clay_construction",
        "after_bake_bread",
        "after_fence_build",
        "harvest_start",
        "when_buying",
        "anytime",
        "before_bake_bread",
        "after_animal_accommodation",
        "before_sow",
    }
)

SUPPORTED_OPERATIONS: frozenset[str] = frozenset(
    {
        "gain_resource",
        "gain_points",
        "discount_cost",
        "modify_capacity",
        "build_stable",
        "exchange",
        "spend_resource",
        "plow_field",
        "renovate",
        "other",  # Checked further via other.kind.
    }
)

SUPPORTED_PREDICATES: frozenset[str] = frozenset(
    {
        "worker_space_used",
        "any_player",
        "house_is",
        "room_count",
        "room_count_in",
        "rooms_at_least",
        "has_stone_house",
        "resource_at_least",
        "resource_greater_than",
        "accumulation_at_least",
        "accumulation_grew_this_round",
        "already_owns_animal_type",
        "animal_count_at_least",
        "at_least_animals",
        "all_animal_types",
        "at_least_fields",
        "field_count",
        "empty_field_count",
        "grain_field_count",
        "grain_harvested_at_least",
        "pasture_count",
        "pasture_size",
        "fence_count_at_least_round",
        "fences_built_at_least",
        "occupation_count",
        "at_least_occupations",
        "at_most_occupations",
        "improvement_count",
        "improvement_played_from_hand",
        "farmyard_all_used",
        "stone_rooms_exceed_people",
        "goods_in_fields_before_final_harvest_at_least",
        "round_has_no_harvest",
        "round_in",
        "family_exactly",
        "lessons_occupants_at_least",
        "goods_on_upcoming_round_spaces",
        "space_occupied",
        "other_player_uses",
        "other_player_only",
        "min_players",
        "max_players",
        "all_accumulated_animals_accommodated",
        "sow_unconditional",
    }
)

SUPPORTED_OTHER_KINDS: frozenset[str] = frozenset(
    {
        "allow_major_via_minor",
        "gain_each_with_at_least",
        "fence_pasture",
        "add_good_to_empty_fields",
        "forbid_house_animals",
        "place_on_round_spaces",
        "substitute_cost",
    }
)

CATEGORIES: tuple[str, ...] = ("trigger", "predicate", "operation", "other.kind")


def _skip_line_comment(code: str, pos: int) -> int:
    nl = code.find("\n", pos)
    return len(code) if nl == -1 else nl + 1


def _skip_block_comment(code: str, pos: int) -> int:
    n = len(code)
    depth = 1
    pos += 2
    while pos < n and depth > 0:
        ch = code[pos]
        if ch == "/" and pos + 1 < n and code[pos + 1] == "*":
            depth += 1
            pos += 2
            continue
        if ch == "*" and pos + 1 < n and code[pos + 1] == "/":
            depth -= 1
            pos += 2
            continue
        pos += 1
    return pos


def _skip_string(code: str, pos: int) -> int:
    n = len(code)
    pos += 1
    while pos < n:
        ch = code[pos]
        if ch == "\\":
            pos += 2
        elif ch == '"':
            return pos + 1
        else:
            pos += 1
    return n


def _skip_raw_string(code: str, pos: int) -> int | None:
    match = RAW_STRING_START_RE.match(code, pos)
    if match is None:
        return None
    end_delim = '"' + match.group(1)
    end = code.find(end_delim, match.end())
    return len(code) if end == -1 else end + len(end_delim)


def _skip_char_or_lifetime(code: str, pos: int) -> int:
    n = len(code)
    if pos + 1 < n and code[pos + 1] == "\\":
        end = code.find("'", pos + 3)
        return pos + 1 if end == -1 else end + 1
    if pos + 2 < n and code[pos + 2] == "'":
        return pos + 3
    return pos + 1


def _skip_attribute(code: str, pos: int) -> int:
    """Skip a Rust attribute starting at ``#[``."""
    n = len(code)
    depth = 1
    pos += 2
    while pos < n and depth > 0:
        ch = code[pos]
        if ch == "/" and pos + 1 < n:
            nxt = code[pos + 1]
            if nxt == "/":
                pos = _skip_line_comment(code, pos)
                continue
            if nxt == "*":
                pos = _skip_block_comment(code, pos)
                continue
        elif ch == '"':
            pos = _skip_string(code, pos)
            continue
        elif ch == "[":
            depth += 1
            pos += 1
            continue
        elif ch == "]":
            depth -= 1
            pos += 1
            continue
        pos += 1
    return pos


def _skip_attributed_item(code: str, pos: int) -> int:
    """Skip any stacked attributes and the Rust item/variant/arm following ``#[cfg(test)]``."""
    n = len(code)
    while pos < n:
        ch = code[pos]
        if ch.isspace():
            pos += 1
        elif ch == "/" and pos + 1 < n and code[pos + 1] == "/":
            pos = _skip_line_comment(code, pos)
        elif ch == "/" and pos + 1 < n and code[pos + 1] == "*":
            pos = _skip_block_comment(code, pos)
        elif ch == "#" and code.startswith("#[", pos):
            pos = _skip_attribute(code, pos)
        else:
            break

    brace_depth = 0
    seen_brace = False
    while pos < n:
        ch = code[pos]
        if ch == "/" and pos + 1 < n:
            nxt = code[pos + 1]
            if nxt == "/":
                pos = _skip_line_comment(code, pos)
                continue
            if nxt == "*":
                pos = _skip_block_comment(code, pos)
                continue
        elif ch == '"':
            pos = _skip_string(code, pos)
            continue
        elif ch == "r" and pos + 1 < n and code[pos + 1] in '#"':
            raw_end = _skip_raw_string(code, pos)
            pos = raw_end if raw_end is not None else pos + 1
            continue
        elif ch == "'":
            pos = _skip_char_or_lifetime(code, pos)
            continue
        elif ch == "{":
            brace_depth += 1
            seen_brace = True
            pos += 1
            continue
        elif ch == "}":
            brace_depth -= 1
            pos += 1
            if seen_brace and brace_depth == 0:
                j = pos
                while j < n and code[j] in " \t":
                    j += 1
                if j < n and code[j] == ",":
                    pos = j + 1
                return pos
            continue
        elif brace_depth == 0 and ch in ";,":
            return pos + 1
        pos += 1
    return pos


_STRIP_TOKEN = re.compile(r'//|/\*|"|\'|#\[cfg\(test\)\]|r["#]')


@lru_cache(maxsize=None)
def strip_cfg_test_and_comments(code: str) -> str:
    """Return Rust source with ``#[cfg(test)]`` items/blocks and comments removed."""
    out: list[str] = []
    i = 0
    while i < len(code):
        match = _STRIP_TOKEN.search(code, i)
        if match is None:
            out.append(code[i:])
            break
        start = match.start()
        if start > i:
            out.append(code[i:start])
        token = match.group(0)
        if token == "//":
            i = _skip_line_comment(code, start)
            out.append("\n")
        elif token == "/*":
            i = _skip_block_comment(code, start)
            out.append(" ")
        elif token == '"':
            end = _skip_string(code, start)
            out.append(code[start:end])
            i = end
        elif token == "'":
            end = _skip_char_or_lifetime(code, start)
            out.append(code[start:end])
            i = end
        elif token.startswith("r"):
            raw_end = _skip_raw_string(code, start)
            if raw_end is not None:
                out.append(code[start:raw_end])
                i = raw_end
            else:
                # `r#type` is a raw identifier, not a raw string: keep the `r`
                # and let the next scan pass handle the following `#...`.
                out.append(code[start])
                i = start + 1
        else:
            i = _skip_attributed_item(code, start + len("#[cfg(test)]"))
    return "".join(out)


_IDENT_RE = re.compile(r"([A-Za-z_][A-Za-z0-9_]*)")
_OUT_OF_LINE_MOD_RE = re.compile(r"\bmod\b[^;{}]*;")
_INCLUDE_RE = re.compile(r"\binclude\b")
_WS_RE = re.compile(r"\s+")


def _try_skip_raw_string_any(code: str, i: int) -> int | None:
    """Skip ``r#"..."#``, ``br#"..."#``, or ``cr#"..."#`` starting at ``i``."""
    n = len(code)
    if code[i] == "r" and i + 1 < n and code[i + 1] in '#"':
        return _skip_raw_string(code, i)
    if code[i] in ("b", "c") and i + 2 < n and code[i + 1] == "r" and code[i + 2] in '#"':
        return _skip_raw_string(code, i + 1)
    return None


def _normalize_posix(path: PurePosixPath) -> str | None:
    """Normalize a relative POSIX path, returning ``None`` if it escapes the scan root."""
    parts: list[str] = []
    for part in path.parts:
        if part in ("", "."):
            continue
        if part == "..":
            if not parts:
                return None
            parts.pop()
        else:
            parts.append(part)
    return "/".join(parts)


def _split_top_level_args(text: str) -> list[str]:
    """Split a comma-separated Rust attribute argument list respecting (), [], {}, and strings."""
    args: list[str] = []
    start = 0
    depth = 0
    i = 0
    n = len(text)
    while i < n:
        ch = text[i]
        if ch == '"':
            i = _skip_string(text, i)
            continue
        raw_end = _try_skip_raw_string_any(text, i)
        if raw_end is not None:
            i = raw_end
            continue
        if ch == "'":
            i = _skip_char_or_lifetime(text, i)
            continue
        if ch in "([{":
            depth += 1
        elif ch in ")]}" and depth > 0:
            depth -= 1
        elif ch == "," and depth == 0:
            args.append(text[start:i].strip())
            start = i + 1
        i += 1
    tail = text[start:].strip()
    if tail:
        args.append(tail)
    return args


def _cfg_predicate_requires_test(pred: str) -> bool:
    """Return True iff a ``cfg(...)`` predicate unconditionally requires ``test``."""
    pred = pred.strip()
    if pred == "test":
        return True
    m = re.fullmatch(r"all\s*\((.*)\)", pred, re.DOTALL)
    if m:
        return any(_cfg_predicate_requires_test(arg) for arg in _split_top_level_args(m.group(1)))
    return False


def _parse_attr_inner(attr_body: str) -> tuple[bool, str | None]:
    """Inspect the inside of ``#[...]`` or ``#![...]``.

    Returns ``(is_cfg_test, path_literal_or_none)``.
    """
    body = attr_body.strip()
    m_cfg = re.fullmatch(r"cfg\s*\((.*)\)", body, re.DOTALL)
    if m_cfg:
        return _cfg_predicate_requires_test(m_cfg.group(1)), None
    m_path = re.fullmatch(r'path\s*=\s*"((?:[^"\\]|\\.)*)"', body, re.DOTALL)
    if m_path:
        return False, m_path.group(1)
    return False, None


def _skip_ws_and_comments(code: str, i: int) -> int:
    n = len(code)
    while i < n:
        if code[i].isspace():
            i += 1
        elif code.startswith("//", i):
            i = _skip_line_comment(code, i)
        elif code.startswith("/*", i):
            i = _skip_block_comment(code, i)
        else:
            break
    return i


def _read_balanced(code: str, i: int, open_ch: str, close_ch: str) -> int:
    """Read from ``open_ch`` at ``i`` to the index just past its matching ``close_ch``."""
    n = len(code)
    depth = 0
    while i < n:
        if code.startswith("//", i):
            i = _skip_line_comment(code, i)
        elif code.startswith("/*", i):
            i = _skip_block_comment(code, i)
        elif code[i] == '"':
            i = _skip_string(code, i)
        elif (raw_end := _try_skip_raw_string_any(code, i)) is not None:
            i = raw_end
        elif code[i] == "'":
            i = _skip_char_or_lifetime(code, i)
        elif code[i] == open_ch:
            depth += 1
            i += 1
        elif code[i] == close_ch:
            depth -= 1
            i += 1
            if depth == 0:
                return i
        else:
            i += 1
    return i


@lru_cache(maxsize=None)
def _parse_rust_module_file(code: str) -> tuple[bool, list[tuple[list[tuple[str, str | None]], str, str | None, bool]], list[tuple[str, bool]]]:
    """Parse one Rust file for:
    - ``has_inner_cfg_test``: whether the file itself has ``#![cfg(test)]`` (top-level)
    - ``out_of_line_mods``: list of ``(inline_scope_chain, mod_name, path_attr, is_cfg_test)``
      where ``inline_scope_chain`` is a list of ``(inline_mod_name, inline_path_attr)``
    - ``includes``: list of ``(include_rel_path, is_cfg_test_context)``
    """
    if (
        "#![" not in code
        and _OUT_OF_LINE_MOD_RE.search(code) is None
        and _INCLUDE_RE.search(code) is None
    ):
        return False, [], []
    n = len(code)
    i = 0
    has_inner_cfg_test = False
    out_of_line_mods: list[tuple[list[tuple[str, str | None]], str, str | None, bool]] = []
    includes: list[tuple[str, bool]] = []

    # Stack of open braces: each entry is either None (non-mod block) or
    # (inline_mod_name, inline_path_attr, inherited_cfg_test).
    brace_stack: list[tuple[str, str | None, bool] | None] = []
    pending_attrs: list[tuple[bool, str | None]] = []

    def current_scope() -> tuple[list[tuple[str, str | None]], bool]:
        chain: list[tuple[str, str | None]] = []
        in_test = False
        for entry in brace_stack:
            if entry is not None:
                chain.append((entry[0], entry[1]))
                if entry[2]:
                    in_test = True
        return chain, in_test

    def in_mod_item_position() -> bool:
        # True if every enclosing brace is an inline `mod ... { ... }` block
        return all(entry is not None for entry in brace_stack)

    while i < n:
        ch = code[i]
        if ch.isspace():
            i = _WS_RE.match(code, i).end()
            continue
        if ch == "/" and i + 1 < n and code[i + 1] == "/":
            i = _skip_line_comment(code, i)
            continue
        if ch == "/" and i + 1 < n and code[i + 1] == "*":
            i = _skip_block_comment(code, i)
            continue
        if ch == '"':
            i = _skip_string(code, i)
            pending_attrs.clear()
            continue
        if ch in ("r", "b", "c"):
            raw_end = _try_skip_raw_string_any(code, i)
            if raw_end is not None:
                i = raw_end
                pending_attrs.clear()
                continue
        if ch == "'":
            i = _skip_char_or_lifetime(code, i)
            pending_attrs.clear()
            continue

        # Inner attribute `#![...]`
        if ch == "#" and code.startswith("#![", i):
            end = _read_balanced(code, i + 2, "[", "]")
            is_ct, _ = _parse_attr_inner(code[i + 3 : end - 1])
            if is_ct and not brace_stack:
                has_inner_cfg_test = True
            i = end
            continue

        # Outer attribute `#[...]`
        if ch == "#" and code.startswith("#[", i):
            end = _read_balanced(code, i + 1, "[", "]")
            pending_attrs.append(_parse_attr_inner(code[i + 2 : end - 1]))
            i = end
            continue

        if ch == "{":
            brace_stack.append(None)
            pending_attrs.clear()
            i += 1
            continue

        if ch == "}":
            if brace_stack:
                brace_stack.pop()
            pending_attrs.clear()
            i += 1
            continue

        # Identifier / keyword
        if ch.isalpha() or ch == "_":
            m_ident = _IDENT_RE.match(code, i)
            if m_ident is not None:
                j = m_ident.end()
                ident = m_ident.group(1)
            else:
                j = i + 1
                while j < n and (code[j].isalnum() or code[j] == "_"):
                    j += 1
                ident = code[i:j]

            # Visibility prefix before `mod`: `pub` or `pub(...)`
            if ident == "pub" and in_mod_item_position():
                k = _skip_ws_and_comments(code, j)
                if k < n and code[k] == "(":
                    k = _read_balanced(code, k, "(", ")")
                    k = _skip_ws_and_comments(code, k)
                if code.startswith("mod", k) and (k + 3 == n or not (code[k + 3].isalnum() or code[k + 3] == "_")):
                    i = k
                    continue
                pending_attrs.clear()
                i = j
                continue

            # `mod <name>;` or `mod <name> { ... }`
            if ident == "mod" and in_mod_item_position():
                k = _skip_ws_and_comments(code, j)
                m_name = _IDENT_RE.match(code, k)
                if m_name:
                    mod_name = m_name.group(1)
                    k2 = _skip_ws_and_comments(code, k + len(mod_name))
                    attrs_cfg_test = any(a[0] for a in pending_attrs)
                    path_attr = next((a[1] for a in reversed(pending_attrs) if a[1] is not None), None)
                    chain, scope_test = current_scope()
                    eff_test = scope_test or attrs_cfg_test
                    if k2 < n and code[k2] == ";":
                        out_of_line_mods.append((chain, mod_name, path_attr, eff_test))
                        pending_attrs.clear()
                        i = k2 + 1
                        continue
                    if k2 < n and code[k2] == "{":
                        brace_stack.append((mod_name, path_attr, eff_test))
                        pending_attrs.clear()
                        i = k2 + 1
                        continue
                pending_attrs.clear()
                i = j
                continue

            # `include!("...")` inside any scope (e.g. `#[cfg(test)] mod p1_tests { include!("p1_tests.rs"); }`)
            if ident == "include":
                k = _skip_ws_and_comments(code, j)
                if k < n and code[k] == "!":
                    k2 = _skip_ws_and_comments(code, k + 1)
                    if k2 < n and code[k2] in "([{":
                        close_ch = {"(": ")", "[": "]", "{": "}"}[code[k2]]
                        end = _read_balanced(code, k2, code[k2], close_ch)
                        inner = code[k2 + 1 : end - 1].strip()
                        m_inc = re.fullmatch(r'"((?:[^"\\]|\\.)*)"', inner)
                        if m_inc:
                            _, scope_test = current_scope()
                            attrs_cfg_test = any(a[0] for a in pending_attrs)
                            includes.append((m_inc.group(1), scope_test or attrs_cfg_test))
                        pending_attrs.clear()
                        i = end
                        continue

            pending_attrs.clear()
            i = j
            continue

        # Any other punctuation resets pending outer attributes
        pending_attrs.clear()
        i += 1

    return has_inner_cfg_test, out_of_line_mods, includes


def _resolve_mod_path(
    owner_path: str,
    inline_scope: list[tuple[str, str | None]],
    mod_name: str,
    path_attr: str | None,
    known_paths: set[str],
) -> str | None:
    """Resolve a Rust out-of-line ``mod <name>;`` declaration strictly per Rust 2018+ rules."""
    p = PurePosixPath(owner_path)
    is_dir_mod = p.name in ("lib.rs", "main.rs", "mod.rs")

    # Compute the base directory for child modules inside `inline_scope`
    if not inline_scope:
        if path_attr is not None:
            # Rust Reference: `#[path = "..."]` outside inline `mod` blocks is ALWAYS
            # relative to the directory containing the source file (`p.parent`).
            norm = _normalize_posix(p.parent / PurePosixPath(path_attr))
            return norm if norm is not None and norm in known_paths else None
        base = p.parent if is_dir_mod else (p.parent / p.stem)
    else:
        base = p.parent if is_dir_mod else (p.parent / p.stem)
        for idx, (scope_name, scope_path) in enumerate(inline_scope):
            if scope_path is not None:
                # `#[path = "..."]` on the outermost inline mod is relative to `p.parent`;
                # nested ones are relative to the enclosing module directory.
                anchor = p.parent if idx == 0 else base
                base = anchor / PurePosixPath(scope_path)
            else:
                base = base / scope_name
        if path_attr is not None:
            norm = _normalize_posix(base / PurePosixPath(path_attr))
            return norm if norm is not None and norm in known_paths else None

    for cand in (base / f"{mod_name}.rs", base / mod_name / "mod.rs"):
        norm = _normalize_posix(cand)
        if norm is not None and norm in known_paths:
            return norm
    return None


def find_out_of_line_cfg_test_paths(sources: dict[str, str]) -> set[str]:
    """Identify out-of-line ``#[cfg(test)]`` module files, test-only ``include!`` targets, and their submodules.

    Covers:
    - Files with top-level inner attribute ``#![cfg(test)]`` (or ``#![cfg(all(..., test, ...))]``)
    - Out-of-line ``#[cfg(test)] mod <name>;`` declarations (any attribute order,
      with optional ``#[path = "..."]`` resolved per Rust Reference rules, and inside
      inline ``mod <scope> { ... }`` blocks)
    - ``include!("...")`` targets inside ``#[cfg(test)]`` modules or test-only files
    - Transitive child ``mod <subname>;`` and ``include!("...")`` files inside test-only modules
    """
    known_paths = set(sources.keys())
    parsed = {path: _parse_rust_module_file(text) for path, text in sources.items()}
    test_only: set[str] = set()
    queue: list[str] = []

    def mark(target: str | None) -> None:
        if target is not None and target not in test_only:
            test_only.add(target)
            queue.append(target)

    for path, (has_inner_ct, mods, includes) in parsed.items():
        if has_inner_ct:
            mark(path)
        for inline_scope, mod_name, path_attr, is_ct in mods:
            if is_ct:
                mark(_resolve_mod_path(path, inline_scope, mod_name, path_attr, known_paths))
        p_parent = PurePosixPath(path).parent
        for inc_rel, is_ct in includes:
            if is_ct:
                norm = _normalize_posix(p_parent / PurePosixPath(inc_rel))
                if norm is not None and norm in known_paths:
                    mark(norm)

    while queue:
        current = queue.pop()
        _, mods, includes = parsed.get(current, (False, [], []))
        for inline_scope, mod_name, path_attr, _ in mods:
            mark(_resolve_mod_path(current, inline_scope, mod_name, path_attr, known_paths))
        c_parent = PurePosixPath(current).parent
        for inc_rel, _ in includes:
            norm = _normalize_posix(c_parent / PurePosixPath(inc_rel))
            if norm is not None and norm in known_paths:
                mark(norm)

    return test_only


def extract_implemented_card_ids(cards_rs: Path) -> list[str]:
    """Mechanically extract implemented ``[A-E]\\d{3}`` IDs from production code."""
    if cards_rs.is_dir():
        paths = sorted(cards_rs.rglob("*.rs"))
        sources = {
            path.relative_to(cards_rs).as_posix(): path.read_text(encoding="utf-8")
            for path in paths
        }
        test_only = find_out_of_line_cfg_test_paths(sources)
        found: set[str] = set()
        for rel, source in sources.items():
            if rel in test_only:
                continue
            prod_code = strip_cfg_test_and_comments(source)
            found.update(CARD_ID_LITERAL_RE.findall(prod_code))
        return sorted(found)

    source = cards_rs.read_text(encoding="utf-8")
    if find_out_of_line_cfg_test_paths({cards_rs.name: source}):
        return []
    prod_code = strip_cfg_test_and_comments(source)
    return sorted(set(CARD_ID_LITERAL_RE.findall(prod_code)))

def normalize_trigger(trigger: str) -> str:
    return TRIGGER_ALIASES.get(trigger, trigger)


def find_missing_vocabulary(spec: dict[str, Any]) -> set[tuple[str, str]] | None:
    """Return missing ``(category, name)`` pairs for a spec, or None if effects is null."""
    effects = spec.get("effects")
    if effects is None:
        return None

    missing: set[tuple[str, str]] = set()

    play = spec.get("play") or {}
    for prereq in play.get("prerequisites") or []:
        if isinstance(prereq, dict):
            pred = prereq.get("predicate") or prereq.get("kind")
            if isinstance(pred, str) and pred and pred not in SUPPORTED_PREDICATES:
                missing.add(("predicate", pred))

    for effect in effects:
        if not isinstance(effect, dict):
            continue
        raw_trigger = effect.get("trigger")
        if isinstance(raw_trigger, str) and raw_trigger:
            norm_trigger = normalize_trigger(raw_trigger)
            if norm_trigger not in SUPPORTED_TRIGGERS:
                missing.add(("trigger", norm_trigger))

        for cond in effect.get("conditions") or []:
            if isinstance(cond, dict):
                pred = cond.get("predicate")
                if isinstance(pred, str) and pred and pred not in SUPPORTED_PREDICATES:
                    missing.add(("predicate", pred))

        for step in effect.get("steps") or []:
            if not isinstance(step, dict):
                continue
            op = step.get("operation")
            if isinstance(op, str) and op and op not in SUPPORTED_OPERATIONS:
                missing.add(("operation", op))
            if op == "other":
                params = step.get("params") if isinstance(step.get("params"), dict) else {}
                kind = params.get("kind") or step.get("kind")
                if not isinstance(kind, str) or not kind:
                    kind = "<unspecified>"
                if kind not in SUPPORTED_OTHER_KINDS:
                    missing.add(("other.kind", kind))

    return missing


def analyze(
    cards_rs: Path,
    specs_dir: Path,
    *,
    include_all_statuses: bool = False,
) -> dict[str, Any]:
    implemented_ids = extract_implemented_card_ids(cards_rs)
    implemented_set = set(implemented_ids)

    specs: dict[str, dict[str, Any]] = {}
    for path in sorted(specs_dir.glob("*.json")):
        data = json.loads(path.read_text(encoding="utf-8"))
        specs[data["card_id"]] = data

    bga_checked_ids: list[str] = []
    bga_checked_unimplemented_ids: list[str] = []
    lane_b_ready_ids: list[str] = []

    impact_cards: dict[tuple[str, str], list[str]] = defaultdict(list)
    solo_cards: dict[tuple[str, str], list[str]] = defaultdict(list)

    for card_id, spec in sorted(specs.items()):
        review_status = (spec.get("review") or {}).get("status")
        is_checked = review_status == "bga_checked"
        if is_checked:
            bga_checked_ids.append(card_id)

        if card_id in implemented_set:
            continue

        if is_checked:
            bga_checked_unimplemented_ids.append(card_id)

        missing = find_missing_vocabulary(spec)
        if missing is None:
            continue

        if is_checked and not missing:
            lane_b_ready_ids.append(card_id)
            continue

        if not is_checked and not include_all_statuses:
            continue

        if not missing:
            continue

        for feat in sorted(missing):
            impact_cards[feat].append(card_id)
        if len(missing) == 1:
            solo_cards[next(iter(missing))].append(card_id)

    def build_entries(items: list[tuple[str, str]]) -> list[dict[str, Any]]:
        entries = []
        for cat, name in items:
            imp = impact_cards[(cat, name)]
            sol = solo_cards[(cat, name)]
            entries.append(
                {
                    "category": cat,
                    "name": name,
                    "impact_count": len(imp),
                    "solo_unlock_count": len(sol),
                    "solo_unlock_ids": sol,
                    "impact_sample_ids": imp[:10],
                }
            )
        entries.sort(
            key=lambda e: (-e["impact_count"], -e["solo_unlock_count"], e["category"], e["name"])
        )
        return entries

    all_missing_keys = list(impact_cards.keys())
    overall_ranking = build_entries(all_missing_keys)
    by_category: dict[str, list[dict[str, Any]]] = {}
    for cat in CATEGORIES:
        cat_keys = [k for k in all_missing_keys if k[0] == cat]
        by_category[cat] = build_entries(cat_keys)

    status_counts = Counter(
        (spec.get("review") or {}).get("status", "unknown") for spec in specs.values()
    )

    return {
        "cards_rs": str(cards_rs.relative_to(ROOT)) if cards_rs.is_relative_to(ROOT) else str(cards_rs),
        "specs_dir": str(specs_dir.relative_to(ROOT)) if specs_dir.is_relative_to(ROOT) else str(specs_dir),
        "ranking_scope": "all_specs_with_effects" if include_all_statuses else "bga_checked_unimplemented",
        "implemented_count": len(implemented_ids),
        "implemented_with_spec_count": sum(1 for cid in implemented_ids if cid in specs),
        "implemented_without_spec_ids": [cid for cid in implemented_ids if cid not in specs],
        "implemented_ids": implemented_ids,
        "total_specs": len(specs),
        "specs_by_review_status": dict(sorted(status_counts.items())),
        "bga_checked_count": len(bga_checked_ids),
        "bga_checked_unimplemented_count": len(bga_checked_unimplemented_ids),
        "lane_b_ready_count": len(lane_b_ready_ids),
        "lane_b_ready_ids": lane_b_ready_ids,
        "trigger_aliases": TRIGGER_ALIASES,
        "missing_overall": overall_ranking,
        "missing_by_category": by_category,
    }


def format_text_report(report: dict[str, Any], top: int) -> str:
    lines: list[str] = []
    lines.append("=== Card Unlock Analysis ===")
    lines.append(f"Implemented cards (src/cards prod): {report['implemented_count']}")
    lines.append(f"Total BGA card specs:                  {report['total_specs']}")
    lines.append(f"  bga_checked total:                   {report['bga_checked_count']}")
    lines.append(
        f"  bga_checked unimplemented:           {report['bga_checked_unimplemented_count']}"
    )
    lines.append(f"Lane-B ready (existing vocab only):    {report['lane_b_ready_count']}")
    lines.append("")
    lines.append("Lane-B ready card IDs:")
    ready_ids: list[str] = report["lane_b_ready_ids"]
    if ready_ids:
        for i in range(0, len(ready_ids), 12):
            lines.append("  " + " ".join(ready_ids[i : i + 12]))
    else:
        lines.append("  (none)")

    scope_label = report["ranking_scope"]
    lines.append("")
    lines.append(f"=== Overall Unimplemented Vocabulary Ranking ({scope_label}, top {top}) ===")
    lines.append(f"  {'Rank':>4}  {'Category':<10}  {'Name':<34}  {'Impact':>6}  {'Solo':>4}")
    for idx, entry in enumerate(report["missing_overall"][:top], 1):
        lines.append(
            f"  {idx:>4}  {entry['category']:<10}  {entry['name']:<34}  "
            f"{entry['impact_count']:>6}  {entry['solo_unlock_count']:>4}"
        )

    for cat in CATEGORIES:
        entries = report["missing_by_category"][cat]
        lines.append("")
        lines.append(f"--- Missing {cat} (top {top} / {len(entries)} total) ---")
        if not entries:
            lines.append("  (none)")
            continue
        lines.append(f"  {'Rank':>4}  {'Name':<38}  {'Impact':>6}  {'Solo':>4}")
        for idx, entry in enumerate(entries[:top], 1):
            lines.append(
                f"  {idx:>4}  {entry['name']:<38}  "
                f"{entry['impact_count']:>6}  {entry['solo_unlock_count']:>4}"
            )

    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Analyze implemented cards and unimplemented BGA card-spec unlock priorities."
    )
    parser.add_argument(
        "--cards-rs",
        type=Path,
        default=DEFAULT_CARDS_RS,
        help="Path to src/cards directory or cards .rs file (default: repo src/cards)",
    )
    parser.add_argument(
        "--specs-dir",
        type=Path,
        default=DEFAULT_SPECS_DIR,
        help="Path to data/bga-card-specs directory",
    )
    parser.add_argument(
        "--json",
        action="store_true",
        help="Output machine-readable JSON",
    )
    parser.add_argument(
        "--top",
        type=int,
        default=15,
        help="Number of rows to display per ranking in text mode (default: 15)",
    )
    parser.add_argument(
        "--include-all-statuses",
        action="store_true",
        help="Include non-bga_checked specs with non-null effects in missing-vocabulary rankings",
    )
    args = parser.parse_args(argv)

    if args.top < 1:
        print("error: --top must be >= 1", file=sys.stderr)
        return 2
    if not (args.cards_rs.is_file() or args.cards_rs.is_dir()):
        print(f"error: cards source not found: {args.cards_rs}", file=sys.stderr)
        return 2
    if not args.specs_dir.is_dir():
        print(f"error: specs directory not found: {args.specs_dir}", file=sys.stderr)
        return 2

    report = analyze(
        args.cards_rs,
        args.specs_dir,
        include_all_statuses=args.include_all_statuses,
    )
    if args.json:
        print(json.dumps(report, ensure_ascii=False, indent=2))
    else:
        print(format_text_report(report, args.top))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
