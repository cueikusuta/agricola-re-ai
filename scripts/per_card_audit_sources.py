"""Static counterpart of build.rs's per-card input and registry route."""

from collections.abc import Collection, Mapping
from pathlib import PurePosixPath
from typing import NamedTuple
import re


PER_CARD_DEFINITION = "card_definition"
BAND_A_COLLECTOR = "verified_band_a_cards"
PER_CARD_COLLECTOR = "all_per_card_definitions"
PER_CARD_DIR = PurePosixPath("src/cards/per_card")

# `src/cards/band_*.rs`, the only card modules allowed to chain the
# generated per-card collector into a registered pool.
BAND_SOURCE = re.compile(r"src/cards/band_[a-z0-9_]+\.rs")
BAND_COLLECTOR_NAME = re.compile(
    r"^pub fn (verified_band_[a-z0-9_]+_cards)\(", re.MULTILINE
)
# Trailing chain of the generated collector: the band must *return* it,
# so the match is anchored to the end of the function body.
PER_CARD_CHAIN = re.compile(
    r"\]\s*\.into_iter\(\s*\)\s*\.chain\(\s*crate::cards::"
    rf"{PER_CARD_COLLECTOR}\(\)"
    r"(?P<wrapper>.*?)\)\s*\.collect\(\s*\)\s*\Z",
    re.DOTALL,
)
# One conjunct of a chain filter: an optional id-prefix slice such as
# `!card.id.starts_with('C')` or `card.id.starts_with('C')`, an exact-id
# drop such as `card.id != "D009"` (Issue #2798), or an exact-id keep such
# as `card.id == "D056"` (Issue #3113, band D's single-card chain), after
# `.into_iter()`.
PER_CARD_PREFIX_TERM = re.compile(r"(!?)\s*card\.id\.starts_with\('([A-Z])'\)")
PER_CARD_ID_EXCLUSION_TERM = re.compile(r'card\.id\s*!=\s*"([^"]+)"')
PER_CARD_ID_INCLUSION_TERM = re.compile(r'card\.id\s*==\s*"([^"]+)"')


def is_per_card_source(path: str) -> bool:
    candidate = PurePosixPath(path)
    return (
        candidate.parent == PER_CARD_DIR
        and candidate.suffix == ".rs"
        and candidate.name != "mod.rs"
    )


def rustfmt_public_function_body(source: str, name: str) -> str | None:
    """Get the body of one top-level, rustfmt-formatted public Rust function."""
    function = re.search(
        rf"^pub fn {re.escape(name)}\([^\n]*\)[^\n{{]*\{{(.*?)^\}}",
        source,
        re.MULTILINE | re.DOTALL,
    )
    return function[1] if function else None


class PerCardRoute(NamedTuple):
    """One registered band's slice of the generated per-card collector.

    A band either chains the whole collector or narrows it with a filter
    of `&&`-joined id-prefix and exact-id terms, mirroring the registry's
    rule that a card id may appear in only one card array: e.g. band A
    keeps the non-C per-card files while band C chains the C-prefixed
    ones (Issue #2777), band A drops D009 by exact id (Issue #2798), and
    band D keeps only D056 through an exact-id chain (Issue #3113).
    """

    pool: str
    required_prefix: str | None = None
    excluded_prefix: str | None = None
    excluded_ids: frozenset[str] = frozenset()
    required_ids: frozenset[str] = frozenset()

    def covers(self, card_id: str) -> bool:
        if self.required_ids and card_id not in self.required_ids:
            return False
        if self.required_prefix is not None and not card_id.startswith(
            self.required_prefix
        ):
            return False
        if self.excluded_prefix is not None and card_id.startswith(
            self.excluded_prefix
        ):
            return False
        return card_id not in self.excluded_ids


def _filter_body(wrapper: str) -> tuple[str, str] | None:
    """Split one chain wrapper into (`.filter(...)` body or "", rest).

    Returns None when a `.filter(` call exists but its parentheses do not
    balance within the wrapper — the slice then cannot be verified.
    """
    start = wrapper.find(".filter(")
    if start < 0:
        return "", wrapper
    open_at = start + len(".filter")  # index of the call's `(`.
    depth = 0
    for end in range(open_at, len(wrapper)):
        if wrapper[end] == "(":
            depth += 1
        elif wrapper[end] == ")":
            depth -= 1
            if depth == 0:
                return wrapper[open_at + 1 : end], wrapper[:start] + wrapper[end + 1 :]
    return None


def _route_from_wrapper(pool: str, wrapper: str) -> PerCardRoute | None:
    """Decode the chain argument into a route, or None when unverifiable."""
    if wrapper is None:
        return None
    split = _filter_body(wrapper)
    if split is None:
        return None
    filter_body, remainder = split
    if re.sub(r"[\s,]", "", remainder) not in ("", ".into_iter()"):
        # An unknown combinator would change which cards the band receives;
        # do not claim a route we cannot verify.
        return None
    required_prefix: str | None = None
    excluded_prefix: str | None = None
    excluded_ids: set[str] = set()
    required_ids: set[str] = set()
    if filter_body:
        closure = re.fullmatch(r"\s*\|card\|\s*(.*?)\s*", filter_body, re.DOTALL)
        if not closure:
            return None
        closure_body = closure.group(1).strip()
        # A block closure (`|card| { .. }`) wraps the same `&&` chain once
        # rustfmt breaks a long filter across lines; drop the outer braces
        # so the term parser sees the bare conjuncts.
        if closure_body.startswith("{") or closure_body.endswith("}"):
            if not (closure_body.startswith("{") and closure_body.endswith("}")):
                return None
            closure_body = closure_body[1:-1].strip()
        for term in closure_body.split("&&"):
            term = term.strip()
            prefix_match = PER_CARD_PREFIX_TERM.fullmatch(term)
            id_match = PER_CARD_ID_EXCLUSION_TERM.fullmatch(term)
            id_keep_match = PER_CARD_ID_INCLUSION_TERM.fullmatch(term)
            if prefix_match and not prefix_match.group(1):
                if required_prefix is not None:
                    return None
                required_prefix = prefix_match.group(2)
            elif prefix_match:
                if excluded_prefix is not None:
                    return None
                excluded_prefix = prefix_match.group(2)
            elif id_match:
                excluded_ids.add(id_match.group(1))
            elif id_keep_match:
                required_ids.add(id_keep_match.group(1))
            else:
                return None
    return PerCardRoute(
        pool,
        required_prefix,
        excluded_prefix,
        frozenset(excluded_ids),
        frozenset(required_ids),
    )


def registered_per_card_routes(
    production: Mapping[str, str], registry_collectors: Collection[str]
) -> list[PerCardRoute]:
    """Recognize the generated inputs only when a registered band collects them.

    Callers supply comment/test-stripped Rust. Each route mirrors the
    rustfmt layout of one band collector's trailing chain, rather than
    treating a call anywhere in a band file as registration.
    """
    routes: list[PerCardRoute] = []
    for path in sorted(production):
        if not BAND_SOURCE.fullmatch(path):
            continue
        source = production[path]
        for name in BAND_COLLECTOR_NAME.findall(source):
            if name not in registry_collectors:
                continue
            body = rustfmt_public_function_body(source, name)
            if not body:
                continue
            match = PER_CARD_CHAIN.search(body)
            if not match:
                continue
            route = _route_from_wrapper(name, match.group("wrapper"))
            if route is not None and route not in routes:
                routes.append(route)
    return routes


def registered_per_card_pool(
    production: Mapping[str, str], registry_collectors: Collection[str]
) -> str | None:
    """Pool that receives every per-card definition, or None.

    Kept for callers that only need an unfiltered route; slice-aware
    callers use :func:`registered_per_card_routes`.
    """
    for route in registered_per_card_routes(production, registry_collectors):
        if (
            route.required_prefix is None
            and route.excluded_prefix is None
            and not route.excluded_ids
        ):
            return route.pool
    return None
