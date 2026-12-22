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
    function = re.search(
        rf"^pub fn {BAND_A_COLLECTOR}\(\) -> Vec<CardDefinition> \{{(.*?)^\}}",
        production.get("src/cards/band_a.rs", ""),
        re.MULTILINE | re.DOTALL,
    )
    if function and re.search(
        rf"\.chain\(\s*crate::cards::{PER_CARD_COLLECTOR}\(\)\s*\)", function[1]
    ):
        return BAND_A_COLLECTOR
    return None
