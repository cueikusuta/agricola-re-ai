"""Static counterpart of build.rs's per-card input and registry route."""

from collections.abc import Collection, Mapping
from pathlib import PurePosixPath
from typing import NamedTuple
import re


PER_CARD_DEFINITION = "card_definition"
BAND_A_COLLECTOR = "verified_band_a_cards"
PER_CARD_COLLECTOR = "all_per_card_definitions"
PER_CARD_DIR = PurePosixPath("src/cards/per_card")

CARD_ID_CONST = re.compile(r"""\bconst\s+([A-Za-z_]\w*)\s*:\s*&\s*(?:'static\s+)?str\s*=\s*"([A-E][0-9]{3})"\s*;""")
CARD_ID_EXPRESSION = (
    r'(?:"(?P<literal>[A-E][0-9]{3})"|(?P<constant>[A-Za-z_]\w*))'
    r'(?:\.(?:to_owned|to_string|into)\(\))?'
)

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
# Conjunctions may combine prefix, exclusion and inclusion tests. Only
# exact-id inclusion tests can be joined by `||`.
PER_CARD_PREFIX_TERM = re.compile(r"(!?)\s*card\.id\.starts_with\('([A-Z])'\)")
PER_CARD_ID_EXCLUSION_TERM = re.compile(r'card\.id\s*!=\s*"([A-Z][0-9]{3})"')
PER_CARD_ID_INCLUSION_TERM = re.compile(r'card\.id\s*==\s*"([A-Z][0-9]{3})"')
PER_CARD_OR_TERM = re.compile(r"([\s(]*)" + PER_CARD_ID_INCLUSION_TERM.pattern + r"([\s)]*)")
# A registry seed function outside the band files may pull one generated
# per-card module directly, for example
# `crate::cards::per_card_generated::a001::card_definition()`.
DIRECT_PER_CARD_DEFINITION_CALL = re.compile(
    r"crate::cards::per_card_generated::([a-z0-9_]+)::card_definition\(\)"
)


def card_id_constants(source: str) -> dict[str, str]:
    """Resolve only unambiguous names within one comment/test-stripped file."""
    constants = {}
    ambiguous = set()
    for name, card_id in CARD_ID_CONST.findall(source):
        if constants.setdefault(name, card_id) != card_id:
            ambiguous.add(name)
    return {name: cid for name, cid in constants.items() if name not in ambiguous}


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
    of `&&`-joined prefix and exact-id terms or `||`-joined exact ids.
    For example, band A excludes C-prefixed ids and specific cards such
    as D056 and D114, which band D collects by exact id.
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


def _exact_id_disjunction(pool: str, expression: str) -> PerCardRoute | None:
    """Grouping cannot change a pure disjunction. Check it balances across terms."""
    ids: set[str] = set()
    depth = 0
    for term in expression.split("||"):
        match = PER_CARD_OR_TERM.fullmatch(term)
        if not match:  # Includes mixed &&/||, calls and empty operands.
            return None
        opening, card_id, closing = match.groups()
        depth += opening.count("(") - closing.count(")")
        if depth < 0:
            return None
        ids.add(card_id)
    if depth:
        return None
    return PerCardRoute(pool, required_ids=frozenset(ids))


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
        # rustfmt may wrap a long predicate in a block closure.
        if closure_body.startswith("{") and closure_body.endswith("}"):
            closure_body = closure_body[1:-1].strip()
        if "||" in closure_body:
            return _exact_id_disjunction(pool, closure_body)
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
                if len(required_ids) > 1:
                    # An id cannot equal two distinct values simultaneously.
                    return None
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


def _split_outer(source: str, separator: str) -> list[str]:
    """Split comment-stripped Rust at outer separators, keeping the tail."""
    parts = []
    start = 0
    stack = []
    closing = {")": "(", "]": "[", "}": "{"}
    for token in re.finditer(r'"(?:\\.|[^"\\])*"|[][(){};,]', source):
        value = token[0]
        if value in "([{":
            stack.append(value)
        elif value in closing:
            if not stack or stack.pop() != closing[value]:
                return []
        elif value == separator and not stack:
            parts.append(source[start:token.start()].strip())
            start = token.end()
    if stack:
        return []
    return parts + [source[start:].strip()]


def _returned_vec_elements(body: str) -> list[str]:
    """Accept only a literal tail vec!, never a discarded setup expression."""
    statements = _split_outer(body, ";")
    if not statements:
        return []
    tail = statements[-1]
    if not tail.startswith("vec![") or not tail.endswith("]"):
        return []
    return _split_outer(tail[5:-1], ",")


def registered_direct_per_card_routes(
    production: Mapping[str, str], registry_collectors: Collection[str]
) -> list[PerCardRoute]:
    """Recognize per-card definitions pulled by a registry seed function.

    A registered seed function outside ``src/cards/band_*.rs`` may call one
    generated per-card module directly, for example
    ``crate::cards::per_card_generated::a001::card_definition()``.
    Only direct elements of the returned vector register cards.
    """
    routes: list[PerCardRoute] = []
    seen: set[PerCardRoute] = set()
    per_card_stems = {
        PurePosixPath(path).stem for path in production if is_per_card_source(path)
    }
    for path in sorted(production):
        source = production[path]
        for name in sorted(set(registry_collectors)):
            body = rustfmt_public_function_body(source, name)
            if not body:
                continue
            if "per_card_generated::" not in body:
                continue
            for element in _returned_vec_elements(body):
                match = DIRECT_PER_CARD_DEFINITION_CALL.fullmatch(element)
                if not match:
                    continue
                stem = match.group(1)
                if stem not in per_card_stems:
                    continue
                route = PerCardRoute(pool=name, required_ids=frozenset({stem.upper()}))
                if route not in seen:
                    seen.add(route)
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
            and not route.required_ids
        ):
            return route.pool
    return None
