"""Guard the canonical BGA card-effect vocabulary (Issue #423).

``docs/bga-card-effect-vocabulary.md`` is the source of truth for the
``trigger`` / ``frequency`` / ``duration`` strings, the good and animal names
and the space identifiers used by ``data/bga-card-specs/*.json`` and
``data/bga-card-tests/*.json``.  The audit in Issue #423 found many spellings
of the same concept; this module keeps the merged spellings from coming back.

The checks are deliberately structural: they read the JSON trees instead of
grepping the raw text, so a value that only appears inside a ``notes`` prose
field is not treated as a violation (the audit keeps such prose verbatim).
"""
from __future__ import annotations

import json
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
SPECS = ROOT / "data" / "bga-card-specs"
TESTS = ROOT / "data" / "bga-card-tests"

# Aliases retired in Issue #423 and the spelling that replaces them.
TRIGGER_ALIASES = {
    "scoring": "end_scoring",
    "final_scoring": "end_scoring",
    "game_end_scoring": "end_scoring",
    "end_game_scoring": "end_scoring",
    "ongoing": "passive",
    "continuous": "passive",
    "any_time": "anytime",
    "after_play_occupation": "after_occupation",
    "end_of_work_phase": "after_work_phase",
    "after_stable_construction": "after_stable_built",
    "after_stables_built": "after_stable_built",
    "each_field_phase": "harvest_field_phase",
}
FREQUENCY_ALIASES = {
    "each_time": "every_use",
    "continuous": "always",
    "once_per_trigger": "once_per_event",
}
DURATION_ALIASES = {"persistent": "permanent"}
TOKEN_ALIASES = {"wild_boar": "boar", "brick": "clay", "wheat": "grain"}
# Test contracts name the action they exercise with a bare event key
# (``{"action": {"scoring": true}}``).  Retired action keys are rejected too,
# but the event field itself is not a vocabulary field on a spec.
RETIRED_EVENT_KEYS = (("scoring", "end_scoring"), ("end_of_work_phase", "after_work_phase"))
PROSE_KEYS = {"notes", "note", "description", "action"}
SPACE_PREDICATES = {
    "action_space_name",
    "accumulation_space_name",
    "is_action_space",
    "is_cumulative_space",
    "action_space_name_in",
    "space_is",
    "space_occupied",
    "occupies_accumulation_space",
    "accumulation_space_unoccupied",
}
SPACE_NAME_KEYS = {"space", "spaces", "space_name", "name"}
GOODS = {"wood", "clay", "reed", "stone", "food", "grain", "vegetable"}
ANIMALS = {"sheep", "boar", "cattle"}
# Engine Good/Animal names plus the pseudo-good placeholders the specs still use.
# The pseudo-goods (Issue #423 F-12/G-07) have no engine type yet; they stay listed
# so that a new spelling shows up here instead of passing silently.
GOOD_POSITIONS = GOODS | ANIMALS | {
    "action_space_use",
    "animal_of_owned_type",
    "any",
    "any_building_resource",
    "any_harvested",
    "bonus_points",
    "building_material_choice",
    "building_resource",
    "card",
    "clay_or_stone",
    "cumulative_resource",
    "family_growth",
    "fence",
    "field_grain",
    "field_tile",
    "planted_type",
    "points",
    "same_animal_as_space",
    "same_good_as_taken",
    "same_resource_taken",
    "same_good_as_taken",
}
ANIMAL_POSITIONS = ANIMALS | {"any_one_type"}
# E130 「子供がほしい」 still has no agreed engine space id (F-17/G-06).
UNRESOLVED_SPACE_NAMES = {"子供がほしい"}


def load(directory: Path, name: str) -> dict:
    return json.loads((directory / f"{name}.json").read_text(encoding="utf-8"))


def walk(node, path=()):
    """Yield ``(path, value)`` for every node, mirroring the JSON structure."""
    yield path, node
    if isinstance(node, dict):
        for key, value in node.items():
            yield from walk(value, path + (key,))
    elif isinstance(node, list):
        for index, value in enumerate(node):
            yield from walk(value, path + (index,))


def is_prose(path) -> bool:
    return bool(path) and isinstance(path[-1], str) and path[-1] in PROSE_KEYS


class VocabularyNormalisation(unittest.TestCase):
    maxDiff = None

    def each_document(self):
        for path in sorted(SPECS.glob("*.json")):
            yield path.stem, json.loads(path.read_text(encoding="utf-8")), "spec"
        for path in sorted(TESTS.glob("*.json")):
            yield path.stem, json.loads(path.read_text(encoding="utf-8")), "test contract"

    def test_no_retired_alias_survives(self):
        """No data file may keep a retired alias outside its prose fields."""
        problems = []
        for card_id, document, kind in self.each_document():
            for path, node in walk(document):
                if isinstance(node, dict):
                    for field, table in (
                        ("trigger", TRIGGER_ALIASES),
                        ("frequency", FREQUENCY_ALIASES),
                        ("duration", DURATION_ALIASES),
                    ):
                        value = node.get(field)
                        if isinstance(value, str) and value in table:
                            problems.append(
                                f"{card_id} ({kind}) {'.'.join(map(str, path))}.{field}"
                                f" = {value!r}, expected {table[value]!r}"
                            )
                    for key in node:
                        if key in PROSE_KEYS or key not in TOKEN_ALIASES:
                            continue
                        problems.append(
                            f"{card_id} ({kind}) {'.'.join(map(str, path))}: key {key!r}"
                            f" is a retired alias of {TOKEN_ALIASES[key]!r}"
                        )
                    for field, table in RETIRED_EVENT_KEYS:
                        if field in node:
                            problems.append(
                                f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                                f" key {field!r} is a retired alias of {table!r}"
                            )
                        if node.get("event") == field:
                            problems.append(
                                f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                                f" event {field!r} is a retired alias of {table!r}"
                            )
                elif isinstance(node, str) and not is_prose(path):
                    for alias, canonical in TOKEN_ALIASES.items():
                        if alias == node or node.startswith(alias + "_") or node.endswith(
                            "_" + alias
                        ) or f"_{alias}_" in node:
                            problems.append(
                                f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                                f" value {node!r} uses retired alias {alias!r}"
                                f" (expected {canonical!r})"
                            )
        self.assertEqual(problems, [], "\n".join(problems))

    def test_good_and_animal_values_use_engine_names(self):
        """Every good/animal position uses a documented spelling.

        Engine ``Good``/``Animal`` serde names are required; the pseudo-goods in
        ``GOOD_POSITIONS`` are tolerated only because the engine has no type for
        them yet (G-07).  The retired aliases are rejected separately by
        ``test_no_retired_alias_survives``.
        """
        problems = []
        for card_id, document, kind in self.each_document():
            for path, node in walk(document):
                if not isinstance(node, dict):
                    continue
                for field in ("good", "animal"):
                    value = node.get(field)
                    if not isinstance(value, str):
                        continue
                    allowed = GOOD_POSITIONS if field == "good" else ANIMAL_POSITIONS
                    # effect-less prose values are allowed; the literal set is not
                    if value not in allowed:
                        problems.append(
                            f"{card_id} ({kind}) {'.'.join(map(str, path))}.{field}"
                            f" = {value!r} is not in {sorted(allowed)}"
                        )
        self.assertEqual(problems, [], "\n".join(problems))

    def test_space_predicates_use_space_key_and_engine_ids(self):
        """Space predicates take ``space``/``spaces`` with snake_case ids."""
        problems = []
        for card_id, document, kind in self.each_document():
            for path, node in walk(document):
                if not isinstance(node, dict):
                    continue
                if node.get("predicate") not in SPACE_PREDICATES:
                    continue
                params = node.get("params")
                if not isinstance(params, dict):
                    continue
                for key in SPACE_NAME_KEYS - {"space", "spaces"}:
                    if key in params:
                        problems.append(
                            f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                            f" predicate {node['predicate']} uses {key!r}"
                            " instead of 'space'"
                        )
                for key in ("space", "spaces"):
                    value = params.get(key)
                    values = value if isinstance(value, list) else [value]
                    for item in values:
                        if isinstance(item, str) and not item.isascii() \
                                and item not in UNRESOLVED_SPACE_NAMES:
                            problems.append(
                                f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                                f" {key} = {item!r} is not an engine space id"
                            )
        self.assertEqual(problems, [], "\n".join(problems))

    def test_numeric_parameter_keys_are_canonical(self):
        """``gain_points`` uses ``points`` and ``grant_action`` uses ``action``."""
        problems = []
        for card_id, document, kind in self.each_document():
            for path, node in walk(document):
                if not isinstance(node, dict):
                    continue
                params = node.get("params")
                if not isinstance(params, dict):
                    continue
                if node.get("operation") == "gain_points" and "amount" in params:
                    if "points" not in params:
                        problems.append(
                            f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                            " gain_points uses 'amount', expected 'points'"
                        )
                if node.get("operation") == "grant_action" and "action_type" in params:
                    if "action" not in params:
                        problems.append(
                            f"{card_id} ({kind}) {'.'.join(map(str, path))}:"
                            " grant_action uses 'action_type', expected 'action'"
                        )
        self.assertEqual(problems, [], "\n".join(problems))

    def test_spec_trigger_frequency_duration_are_snake_case(self):
        """Every vocabulary string is lower snake_case (no camelCase/hyphens)."""
        problems = []
        for card_id, document, _ in self.each_document():
            for path, node in walk(document):
                if not isinstance(node, dict):
                    continue
                for field in ("trigger", "frequency", "duration"):
                    value = node.get(field)
                    if not isinstance(value, str):
                        continue
                    if value != value.lower() or not all(
                        part.isalnum() for part in value.split("_")
                    ):
                        problems.append(
                            f"{card_id} {'.'.join(map(str, path))}.{field}"
                            f" = {value!r} is not lower snake_case"
                        )
        self.assertEqual(problems, [], "\n".join(problems))


class TestContractDslKeys(unittest.TestCase):
    """Test contracts may describe an action with their own DSL keys.

    ``action_type`` inside a test contract's ``action`` block names the action
    the case exercises (e.g. ``build_room``); it is not the spec's
    ``grant_action`` parameter, so the ``action`` rename does not apply there.
    """

    def test_action_type_values_are_action_identifiers(self):
        problems = []
        for path in sorted(TESTS.glob("*.json")):
            document = json.loads(path.read_text(encoding="utf-8"))
            for index, case in enumerate(document.get("cases", [])):
                action = case.get("action")
                if not isinstance(action, dict) or "action_type" not in action:
                    continue
                value = action["action_type"]
                if not isinstance(value, str) or not value.isascii():
                    problems.append(f"{path.stem} case {index}: action_type = {value!r}")
        self.assertEqual(problems, [], "\n".join(problems))


class CardUseActionKeys(unittest.TestCase):
    """The card-use action enum is separate from the effect triggers.

    ``play.action`` accepts ``occupation`` / ``minor_improvement`` / ... — not a
    trigger name — so the effect vocabulary is not applied there.
    """

    def test_play_action_uses_the_card_use_enum(self):
        allowed = {"occupation", "minor_improvement", "major_improvement", "special", "unknown"}
        problems = []
        for path in sorted(SPECS.glob("*.json")):
            spec = json.loads(path.read_text(encoding="utf-8"))
            action = spec.get("play", {}).get("action")
            if action not in allowed:
                problems.append(f"{path.stem}: play.action = {action!r}")
        self.assertEqual(problems, [], "\n".join(problems))


class DocumentedVocabulary(unittest.TestCase):
    def test_document_records_every_retired_alias(self):
        document = (ROOT / "docs" / "bga-card-effect-vocabulary.md").read_text(
            encoding="utf-8"
        )
        for table in (TRIGGER_ALIASES, FREQUENCY_ALIASES, DURATION_ALIASES, TOKEN_ALIASES):
            for alias, canonical in table.items():
                self.assertIn(f"`{alias}`", document, f"{alias} is undocumented")
                self.assertIn(f"`{canonical}`", document, f"{canonical} is undocumented")

    def test_d009_keeps_the_animal_cost_in_cost_expr(self):
        """D009 cannot express an animal cost in play.cost (G-02)."""
        spec = load(SPECS, "D009")
        self.assertIsNone(spec["play"]["cost"])
        self.assertEqual(
            spec["play"]["cost_expr"],
            {"type": "item", "item": {"kind": "animal", "animal": "sheep", "amount": 2}},
        )


if __name__ == "__main__":
    unittest.main()
