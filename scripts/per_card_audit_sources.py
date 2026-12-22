"""Static counterpart of build.rs's per-card input and registry route."""

from collections.abc import Collection, Mapping
from pathlib import PurePosixPath
import re


PER_CARD_DEFINITION = "card_definition"
BAND_A_COLLECTOR = "verified_band_a_cards"
PER_CARD_COLLECTOR = "all_per_card_definitions"
PER_CARD_DIR = PurePosixPath("src/cards/per_card")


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


def registered_per_card_pool(
    production: Mapping[str, str], registry_collectors: Collection[str]
) -> str | None:
    """Recognize the generated inputs only when the registered band collects them.

    Callers supply comment/test-stripped Rust. The function boundaries mirror
    the rustfmt layout of this collector, rather than treating a call anywhere
    in band_a.rs as registration.
    """
    if BAND_A_COLLECTOR not in registry_collectors:
        return None
    body = rustfmt_public_function_body(
        production.get("src/cards/band_a.rs", ""), BAND_A_COLLECTOR
    )
    if body and re.search(
        rf"\]\s*\.into_iter\(\s*\)\s*\.chain\(\s*crate::cards::{PER_CARD_COLLECTOR}\(\)"
        # The chain may carry an adapter tail before collect(): since Issue
        # #2798 the band-A output filters D009 out with
        # `.into_iter().filter(...)`. Anchor only on the final collect() —
        # a discarded temporary (`let _unused = ...;`) never ends the body
        # with one, so it stays unregistered.
        r".*?\.collect\(\s*\)\s*\Z",
        body,
        re.DOTALL,
    ):
        return BAND_A_COLLECTOR
    return None
