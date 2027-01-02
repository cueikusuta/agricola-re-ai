#!/usr/bin/env python3
"""Expand the curated BGA effect table into per-card spec and test JSON files.

Issue #202.  The BGA wiki text for each card was read by a human (AI) reviewer and
reduced to a compact, machine-checkable effect table below.  This script only
expands that table plus the already-collected base ledger metadata into the files
required by ``schemas/bga-card-spec.schema.json`` and
``schemas/bga-card-test.schema.json``.  It never guesses: a card whose effect the
reviewer could not reduce to the documented vocabulary stays out of the table and
therefore keeps ``inventory_only`` in the base ledger.

Usage::

    python scripts/build_bga_card_specs.py [--cards A002,B004] [--force]

Without ``--force`` an existing ``data/bga-card-specs/<ID>.json`` is left alone so
hand-written snapshots are never clobbered.
"""
from __future__ import annotations

import argparse
import csv
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
BASE = ROOT / "data" / "bga-card-base-ledger.csv"
SPECS = ROOT / "data" / "bga-card-specs"
TESTS = ROOT / "data" / "bga-card-tests"
RUST_SCENARIOS = ROOT / "tests" / "card_scenarios"
JA_LIST = "https://agricola.cloudfree.jp/cardlist/"
EN_LIST = "https://agricola.cloudfree.jp/cardlist_en/"
CHECKED_ON = "2026-11-09"
# Shared review-notes suffix of the livestock-holding chapter (t_14aada1d):
# every holding card records the same settled common-platform facts.
HOLDING_REVIEW_NOTES = (
    " Common card-holding infrastructure implemented in src/card_animal_hold.rs "
    "(SlotKind + SlotCapacity); the capacity is recomputed from live state and "
    "animals kept here count as accommodated on the farm. Excess-animal rule "
    "(settled): when this card's capacity shrinks (a field is sown on, grain is "
    "spent, a pasture is removed), the surplus animals are returned to the "
    "general supply immediately; the engine's deterministic default removes the "
    "most recently placed animal, while the official rule lets the owner choose "
    "which surplus animal leaves."
)


# --- step helpers ---------------------------------------------------------
def gain(good, amount, **extra):
    params = {"good": good, "amount": amount}
    params.update(extra)
    return {"operation": "gain_resource", "target": "owner", "params": params}


def spend(good, amount, **extra):
    params = {"good": good, "amount": amount}
    params.update(extra)
    return {"operation": "spend_resource", "target": "owner", "params": params}


def points(amount, **extra):
    params = {"points": amount}
    params.update(extra)
    return {"operation": "gain_points", "target": "owner", "params": params}


def plow(amount=1, **extra):
    params = {"amount": amount}
    params.update(extra)
    return {"operation": "plow_field", "target": "board", "params": params}


def stable(amount=1, **extra):
    params = {"amount": amount}
    params.update(extra)
    return {"operation": "build_stable", "target": "board", "params": params}


def renovate(**extra):
    params = dict(extra)
    return {"operation": "renovate", "target": "board", "params": params}


def action(name, **extra):
    params = {"action": name}
    params.update(extra)
    return {"operation": "grant_action", "target": "owner", "params": params}


def capacity(**extra):
    params = dict(extra)
    return {"operation": "modify_capacity", "target": "board", "params": params}


def exchange(**extra):
    params = dict(extra)
    return {"operation": "exchange", "target": "owner", "params": params}


def choice(**extra):
    params = {"kind": "choice"}
    params.update(extra)
    return {"operation": "other", "target": "owner", "params": params}


def discount_cost(**extra):
    params = dict(extra)
    return {"operation": "discount_cost", "target": "owner", "params": params}


def special(kind, **extra):
    params = {"kind": kind}
    params.update(extra)
    return {"operation": "other", "target": "owner", "params": params}


# --- quantity helpers ----------------------------------------------------
def count(source):
    return {"op": "count", "args": [source]}


def per(source, amount):
    return {"op": "per", "args": [source, amount]}


def res(good):
    return {"op": "resource_count", "args": [good]}


def table(key, mapping):
    return {"op": "table", "args": [key, mapping]}


def remaining_rounds():
    return {"op": "count", "args": ["remaining_rounds"]}


def threshold_table(key, pairs):
    args = ["threshold_table", key]
    args.extend({"threshold": t, "amount": a} for t, a in pairs)
    return {"op": "custom", "args": args}


def round_food(good="food", amounts=None):
    """Place goods on upcoming round spaces (see place_on_round_spaces)."""
    params = {"good": good}
    if amounts is not None:
        params["amounts"] = amounts
    return params


# --- effect helper -------------------------------------------------------
def effect(
    trigger,
    steps,
    cond=None,
    optional=False,
    freq="once_per_play",
    dur="instant",
    snap="after_event",
    order=0,
    decision="none",
    notes=None,
):
    item = {
        "trigger": trigger,
        "conditions": cond or [],
        "steps": steps,
        "optional": optional,
        "frequency": freq,
        "duration": dur,
        "snapshot": snap,
        "order": order,
        "decision_owner": decision,
    }
    if notes:
        item["notes"] = notes
    return item


def cond(predicate, **params):
    return {"predicate": predicate, "params": params}


def case(cid, setup, act, expected, scope="effect_only", notes=None):
    item = {"id": cid, "scope": scope, "setup": setup, "action": act, "expected": expected}
    if notes:
        item["notes"] = notes
    return item


# --- prerequisite structures --------------------------------------------
PREREQ = {
    "D004": [cond("occupation_count", n=3)],
    "C010": [cond("major_improvement_count", n=2)],
    "A008": [cond("occupation_count", n=2), cond("improvement_count", n=2)],
    "A009": [cond("animal_count_at_least", animal="sheep", n=1)],
    "A010": [cond("house_is", house="wood")],
    "A013": [cond("house_is", house="wood"), cond("room_count", n=2)],
    "A018": [cond("occupation_count", n=2)],
    "A020": [cond("round_in", values=[1, 2, 3, 4, 5])],
    "A021": [cond("occupation_count", n=1)],
    "A024": [cond("occupation_count", n=2)],
    "A026": [cond("grain_field_count", n=2)],
    "A029": [cond("occupation_count", n=2)],
    "A030": [cond("grain_field_count", n=0)],
    "A033": [cond("farmyard_all_used")],
    "A034": [cond("occupation_count", n=2)],
    # A044 池の小屋: 条件「ちょうど職業2」 (base ledger `prerequisite` column and
    # the referenced BGA wiki page ?p=3381). "Exactly 2" is a lower AND an upper
    # bound; PR #409 carried the same fix on a stale stack.
    "A044": [cond("occupation_count", n=2, max=2)],
    "A045": [cond("house_is", house="wood")],
    # A052 手投げ斧: 条件「ラウンド7またはその後に出す」 (base ledger
    # `prerequisite` column, BGA wiki ?p=3373). `round_gte` is the documented
    # round-minimum predicate (docs/bga-card-effect-vocabulary.md); B051
    # 採掘シャベル carries the same printed condition as `round_in [7..14]`.
    "A052": [cond("round_gte", n=7)],
    "A054": [cond("occupation_count", max=3)],
    # A065 ペレット種子: the base ledger prerequisite column records 畑3.
    "A065": [cond("field_count", n=3)],
    "A068": [cond("empty_field_count", n=1)],
    "A069": [
        {
            "predicate": "occupation_count_gte",
            "params": {"count": 2},
            "negate": False,
        }
    ],
    "B006": [cond("occupation_count", n=1)],
    "B021": [cond("occupation_count", n=1)],
    # B018 草地鍬: 条件「職業2とストックに建設資材1」 (base ledger
    # `prerequisite` column and the referenced BGA wiki page ?p=3239).
    # 建設資材 follows the D022 労働許可証 reading (wood/clay/reed/stone
    # combined count); that combined count has no dedicated predicate yet,
    # so the half stays raw_text like D022's own prerequisite.
    # Lookout Revised Edition Appendix p. 3 reproduces B019 with 1 Occupation.
    "B019": [cond("occupation_count", n=1)],
    "B018": [cond("occupation_count", n=2),
             cond("raw_text",
                  text="ストックに建設資材1: 木材・レンガ・葦・石の合計が1以上（D022 労働許可証と同じ読み）")],
    "B033": [cond("house_is", house=["clay", "stone"])],
    "B037": [cond("field_count", n=6), cond("all_animal_types")],
    "B073": [cond("occupation_count", n=3)],
    "A061": [cond("has_improvement", kind="baking_improvement")],
    "C011": [cond("occupation_count", n=2)],
    "D006": [cond("occupation_count", n=2)],
    "D010": [cond("occupation_count", n=5)],
    "D019": [cond("occupation_count", n=1)],
    "D021": [cond("has_empty_room")],
    "D028": [cond("occupation_count", n=2)],
    "C007": [cond("pasture_count", n=1)],
    "C011": [cond("occupation_count", n=2)],
    "E038": [cond("occupation_count", n=3)],
    "C017": [cond("field_count", n=3)],
        "C023": [cond("occupation_count", n=0)],
        "C029": [cond("resource_count", good="grain", n=0)],
        "C036": [cond("occupation_count", n=1)],
        "C050": [cond("stable_count", n=3), cond("pasture_count", n=3)],
        "C052": [cond("has_improvement", kind="cooking_improvement")],
        "C058": [cond("occupation_count", n=1)],
    "D005": [cond("cultivated_fields_at_least", n=1)],
    "D070": [cond("field_count", n=2)],
    "A013": [cond("house_is", house="wood"), cond("room_count", n=2)],
    "A027": [cond("has_improvement", kind="fireplace"),
             cond("has_improvement", kind="cooking_hearth")],
    "A057": [cond("unused_farmyard_spaces_at_least", n=4)],
    "B154": [cond("animal_count_less", animal="sheep", n=7)],
    "C001": [cond("occupation_count", n=2)],
    "C007": [cond("pasture_count", n=1)],
    "C011": [cond("occupation_count", n=2)],
    "E038": [cond("occupation_count", n=3)],
    "C017": [cond("field_count", n=3)],
    "C003": [cond("has_unplaced_person", scope="owner", min=1)],
    "C020": [cond("round_in", values=[9, 10, 11, 12, 13, 14])],
    "C072": [cond("occupation_count", n=2)],
    "C074": [cond("occupation_count", n=1)],
    "C076": [cond("occupation_count", n=3)],
    "C079": [cond("occupation_count", n=2)],
    "C081": [cond("resource_at_least", good="reed", n=1),
             cond("resource_at_least", good="stone", n=1)],
    "C084": [cond("occupation_count", n=2)],
    "D038": [cond("occupation_count", n=2)],
    "D040": [cond("field_count", n=2), cond("occupation_count", n=1)],
    "D041": [cond("occupation_count", n=3)],
    "D052": [cond("occupation_count", n=1)],
    "D079": [cond("round_in", values=list(range(1, 9)))],
    "E001": [cond("fences_built_at_least", n=15)],
    "E004": [cond("grain_field_count", n=1)],
    "E016": [cond("all_animal_types")],
    "E024": [cond("occupation_count", n=2)],
    "E025": [cond("grain_field_count", n=2)],
    "E029": [cond("worker_on_space", space="day_laborer")],
    "E033": [cond("fenced_stable_count", n=1)],
    "E036": [cond("pasture_count", n=1)],
    "E037": [cond("animal_count_at_least", animal="cattle", n=1)],
    "E039": [cond("animal_count_at_least", animal="boar", n=1)],
    # PR #2188 cards with prerequisites
    "A046": [cond("pasture_count", n=1, max=1)],
    "D047": [cond("cards_in_front", n=10)],
    "D078": [cond("occupation_count", n=3)],
    "E041": [cond("cards_in_front", n=5)],
    "E042": [cond("has_improvement", kind="well")],
    "E043": [cond("stable_count", n=1)],
    "E044": [cond("at_least_fields", n=3)],
    "E046": [cond("occupation_count", n=2, max=2)],
}

# --- curated card table --------------------------------------------------
CARDS = {
    "E113": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_family_growth", [gain("vegetable", 1)],
                   freq="every_use", dur="permanent",
                   notes="The card owner gains 1 vegetable for each own completed Family Growth action, even if another card provided the action."),
        ],
        "checked_by": "Japanese printed card face and actual engine actions",
        "checked_on": "2026-12-18",
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/E113.jpg",
                "language": "ja",
                "checked_on": "2026-12-18",
                "note": "Japanese printed card face: 1+, mandatory vegetable after each own family-growth action.",
            }
        ],
        "notes": "The reward is once per actual own growth action, not tied to the space. Declining a granted action or another player's growth does not grant it.",
        "tests": [
            case("E113-vegetable-on-family-growth", {"this_card": "in_play"},
                 {"trigger": "after_family_growth", "source": "worker_or_card", "actor": "owner"},
                 {"gains": {"vegetable": 1}}),
            case("E113-multiple-family-growth", {"this_card": "in_play"},
                 {"trigger": "after_family_growth", "actor": "owner", "repeat": 2},
                 {"gains": {"vegetable": 2}}),
            case("E113-not-triggered-on-other-spaces", {"this_card": "in_play"},
                 {"trigger": "after_worker_space", "space": "day_laborer", "growth_completed": False},
                 {"gains": {}}),
        ],
    },
    "A002": {
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [plow(1)])],
        "notes": "Plow 1 field, then pass the card to the left neighbour's hand.",
        "tests": [
            case("A002-normal", {"fields": 2}, {"play": "A002"},
                 {"fields": 3, "post_play": "left_neighbor_hand"}),
            case("A002-boundary", {"fields": 5}, {"play": "A002"},
                 {"fields": 6, "post_play": "left_neighbor_hand"},
                 "effect_only", "field count is not capped by the card itself"),
        ],
    },
    "A007": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [gain("food", per(count("grain_field"), 1)),
                               gain("grain", per(count("vegetable_field"), 1))])
        ],
        "notes": "One food per growing grain field and one grain per growing vegetable field, including virtual fields explicitly identified as fields under Lookout Appendix p. 3. Empty fields, loose crops and non-food goods on fields do not qualify. The traveling arrow sends the card to the left neighbor after the gain.",
        "implementation_status": "tested",
        "tests": [
            case("A007-normal", {"grain_fields": 2, "vegetable_fields": 1}, {"play": "A007"},
                 {"food_delta": 2, "grain_delta": 1}),
            case("A007-zero", {"grain_fields": 0, "vegetable_fields": 0}, {"play": "A007"},
                 {"food_delta": 0, "grain_delta": 0}),
        ],
    },
    "A008": {
            "post": "left_neighbor_hand",
            "effects": [effect("on_play", [gain("grain", 1), gain("vegetable", 1)])],
            "notes": "Gain 1 grain and 1 vegetable; pass left.",
            "implementation_status": "tested",
            "tests": [
                case("A008-normal", {"grain": 0, "vegetable": 0}, {"play": "A008"},
                     {"grain_delta": 1, "vegetable_delta": 1}),
                case("A008-not-triggered", {"occupations_played": 1, "improvements_played": 2},
                 {"play": "A008"}, {"play_rejected": True}),
        ],
    },
    "A011": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("boar", 1)]),
            effect("passive", [capacity(scope="unplanted_field", animal="boar", animal_capacity=1)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Gain 1 wild boar on play; each unplanted field tile holds 1 wild boar."
                 + HOLDING_REVIEW_NOTES,
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("A011-normal", {"boar": 0}, {"play": "A011"},
                 {"boar_delta": 1}),
            case("A011-capacity", {"unplanted_fields": 2, "boar": 1},
                 {"play": "A011"}, {"boar_capacity": 2}),
            case("A011-sow-shrinks-capacity-and-returns-excess",
                 {"unplanted_fields": 2, "boars_on_card": 2}, {"sow": 1},
                 {"boar_capacity": 1, "boar_delta": -1,
                  "excess_returned": "most_recent_first"},
                 notes="Sowing one unplanted field shrinks the space by 1; the "
                       "surplus boar returns to the general supply immediately "
                       "(deterministic default: most recently placed first, the "
                       "official rule lets the owner choose)."),
            case("A011-harvested-field-rejoins-capacity",
                 {"unplanted_fields": 0, "fields_harvested_back_to_empty": 1},
                 {"run_harvest": True}, {"boar_capacity": 1},
                 notes="A field whose crop is fully harvested becomes unplanted "
                       "again and counts toward the boar capacity once more."),
            case("A011-onplay-boar-needs-a-free-slot",
                 {"unplanted_fields": 0, "free_farm_slots": 0},
                 {"play": "A011"}, {"boar_delta": 0},
                 notes="The on-play boar is accommodated on this card, then the "
                       "farm, then a free unfenced stable, then as pet; with no "
                       "free slot anywhere the boar is not gained (it does not "
                       "enter the general supply)."),
        ],
    },
    "A016": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("clay", 1)]),
            effect("passive", [special("substitute_cost", material_from="wood", material_to="clay",
                                       scope="fence_building")],
                   optional=True, decision="owner", freq="always", dur="permanent",
                   snap="live_state", order=1,
                   notes="Each paid fence can be paid with wood or clay. First apply any free fences; "
                         "the owner then chooses how many remaining wood payments to replace."),
        ],
        "extra_references": [
            {"url": "https://agricola.cloudfree.jp/wp-content/uploads/A016.jpg",
             "language": "ja", "checked_on": "2026-12-16",
             "note": "Printed Japanese card image: clay is optional in place of wood when building fences."},
            {"url": "https://lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=7",
             "language": "en", "checked_on": "2026-12-16",
             "note": "Lookout 2016 appendix, p. 7: each new fence is priced independently at one wood."},
        ],
        "notes": "Gain 1 clay on play. In an explicit fencing payment, the owner can use all wood, "
                 "all clay, or any affordable mix after applying fence discounts. An unspecified "
                 "payment retains the existing automatic rule for compatibility; this is not forced "
                 "on players who provide an explicit choice. See #550 and #1647.",
        "tests": [
            case("A016-normal", {"clay": 0}, {"play": "A016"}, {"clay_delta": 1}),
            case("A016-substitute", {"clay": 4, "wood": 0, "fence_segments": 4},
                 {"build_fences": 4, "selected_clay": 4}, {"wood_spent": 0, "clay_spent": 4}),
            case("A016-chooses-wood", {"clay": 4, "wood": 4, "fence_segments": 4},
                 {"build_fences": 4, "selected_clay": 0}, {"wood_spent": 4, "clay_spent": 0}),
            case("A016-mixed-payment", {"clay": 4, "wood": 4, "fence_segments": 4},
                 {"build_fences": 4, "selected_clay": 2}, {"wood_spent": 2, "clay_spent": 2}),
            case("A016-free-wood-first", {"clay": 1, "wood": 0, "fence_segments": 3, "free_fence_wood": 2},
                 {"build_fences": 3, "selected_clay": 1}, {"wood_spent": 0, "clay_spent": 1}),
            case("A016-insufficient", {"clay": 2, "wood": 1, "fence_segments": 4},
                 {"build_fences": 4}, {"legal": False, "wood_spent": 0, "clay_spent": 0, "fences_added": 0},
                 scope="legal_play"),
        ],
    },
    "A021": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [action("family_growth"), gain("food", 1)],
                   cond=[cond("worker_space_used", space="build_rooms"),
                         cond("rooms_exceed_people")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "After Build Rooms while rooms exceed people: also Family Growth and 1 food.",
        "tests": [
            case("A021-normal", {"rooms": 3, "people": 2}, {"build_rooms": 1},
                 {"family_growth_granted": True, "food_delta": 1}),
            case("A021-not-triggered", {"rooms": 2, "people": 2}, {"build_rooms": 1},
                 {"family_growth_granted": False, "food_delta": 0}),
        ],
    },
    "A024": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [action("bake_bread")],
                   cond=[cond("worker_space_used", spaces=["farmland", "cultivation"])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "After Farmland or Cultivation: an additional Bake Bread action.",
        "tests": [
            case("A024-normal", {"bread_oven": True}, {"use_space": "cultivation"},
                 {"bake_bread_granted": True}),
            case("A024-not-triggered", {"bread_oven": True}, {"use_space": "forest"},
                 {"bake_bread_granted": False}),
        ],
    },
    "A026": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("ignore_occupation", space="wish_for_children",
                                       occupied_by_others=True)],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": (
            "Wish for Children spaces stay usable when one other player occupies them. "
            "Implemented for both FamilyGrowthWithRoom (\"Basic Wish for Children\", "
            "room required) and FamilyGrowthNoRoom (\"Urgent Wish for Children\", "
            "without room; confirmed by BGA Bug #69857). ModestFamilyGrowth is an "
            "engine-specific extra action space not named \"wish_for_children\" in "
            "the spec vocabulary, so it remains excluded."
        ),
        "implementation_status": "implemented",
        "tests": [
            case("A026-normal", {"space_occupied_by_other": True}, {"use_space": "wish_for_children"},
                 {"action_allowed": True}),
            case("A026-not-triggered", {"space_occupied_by_other": True}, {"use_space": "farmland"},
                 {"action_allowed": False}),
        ],
    },
    "A029": {
        "post": "played_area",
        "effects": [
            effect("round_end",
                   [spend("grain", 1), points(1), gain("food", 1, target="all_other_players")],
                   optional=True, freq="once_per_round", dur="permanent",
                   decision="owner"),
        ],
        "notes": "Returning-home phase: pay exactly 1 grain for 1 point; each other player gets 1 food.",
        "tests": [
            case("A029-normal", {"grain": 2}, {"decline_round_bonus": False},
                 {"grain_delta": -1, "points_delta": 1, "other_players_food_delta": 1}),
            case("A029-not-triggered", {"grain": 0}, {"decline_round_bonus": False},
                 {"grain_delta": 0, "points_delta": 0, "other_players_food_delta": 0}),
            case("A029-declined", {"grain": 2}, {"decline_round_bonus": True},
                 {"grain_delta": 0, "points_delta": 0}),
        ],
    },
    "A030": {
        "post": "played_area",
        "effects": [
            effect("after_bake_bread", [spend("grain", 1), gain("food", 2), points(1)],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Each Bake Bread: may exchange exactly 1 grain for 2 food and 1 point.",
        "implementation_status": "tested",
        "tests": [
            case("A030-normal", {"grain": 1}, {"use_card": True},
                 {"grain_delta": -1, "food_delta": 2, "points_delta": 1}),
            case("A030-not-triggered", {"grain": 0}, {"use_card": True},
                 {"grain_delta": 0, "food_delta": 0, "points_delta": 0}),
        ],
    },
    "A033": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [points(per(remaining_rounds(), 1)),
                    gain("food", per(remaining_rounds(), 2))]),
        ],
        "notes": "Gain 1 point and 2 food for each complete round still to play.",
        "implementation_status": "tested",
        "tests": [
            case("A033-normal", {"remaining_rounds": 5}, {"play": "A033"},
                 {"points_delta": 5, "food_delta": 10}),
            case("A033-boundary", {"remaining_rounds": 0}, {"play": "A033"},
                 {"points_delta": 0, "food_delta": 0}),
        ],
    },
    "A041": {
        "post": "played_area",
        "effects": [
            effect("after_upgrade_fireplace",
                   [gain("wood", 2), gain("vegetable", 1)],
                   freq="every_use", dur="permanent",
                   notes="not retroactive"),
        ],
        "notes": "Each Fireplace-to-Cooking-Hearth upgrade: gain 2 wood and 1 vegetable.",
        "tests": [
            case("A041-normal", {"fireplaces": 1}, {"upgrade_fireplace": 1},
                 {"wood_delta": 2, "vegetable_delta": 1}),
            case("A041-not-triggered", {"cooking_hearths": 0}, {"bake_bread": 1},
                 {"wood_delta": 0, "vegetable_delta": 0}),
        ],
    },
    "A054": {
        "post": "played_area",
        "implementation_status": "tested",
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/A054.jpg",
                "language": "ja",
                "checked_on": "2026-12-18",
                "note": "Printed Credit: maximum three occupations, five immediate food, and the non-harvest round-end debt."
            },
        ],
        "effects": [
            effect("on_play", [gain("food", 5)]),
            effect("round_end",
                   [spend("food", 1, otherwise="begging_marker")],
                   cond=[cond("round_has_no_harvest")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 5 food on play; at the end of each non-harvest round pay 1 food or take a begging marker.",
        "tests": [
            case("A054-normal", {"food": 0}, {"play": "A054"}, {"food_delta": 5}),
            case("A054-pay", {"food": 3}, {"end_round": "no_harvest"},
                 {"food_delta": -1, "begging_markers": 0}),
            case("A054-cannot-pay", {"food": 0}, {"end_round": "no_harvest"},
                 {"food_delta": 0, "begging_markers": 1}),
        ],
    },
    "A055": {
            "post": "played_area",
            "effects": [
                effect("after_improvement", [gain("food", 1)],
                       freq="every_use", dur="permanent",
                       notes="Each time the owner builds a major or minor improvement, including this card itself, gain 1 food. Owner only; other players' improvements do not trigger."),
            ],
            "status": "bga_checked",
            "implementation_status": "tested",
            "unresolved": [],
            "checked_by": "Japanese card face, AgricolaDB transcription, BGA Wiki and Unofficial Compendium v4.1 cross-check",
            "checked_on": "2026-12-18",
            "notes": "The Japanese card face shows two required resources (1 wood and 1 clay, not an alternative). There is no prerequisite or printed point value. The effect is 1 food after each own major or minor improvement, including this card. Standard 2-4 player definitions are unchanged. Issue #91 tracks source review; no verification ledger entry is changed here.",
            "extra_references": [
                {
                    "url": "https://agricola.cloudfree.jp/wp-content/uploads/A055.jpg",
                    "language": "ja",
                    "checked_on": "2026-12-18",
                    "note": "Japanese printed card face, hosted by the BGA card wiki.",
                },
                {
                    "url": "https://www.reedstonefood.com/agricola/compendium",
                    "language": "en",
                    "checked_on": "2026-11-09",
                    "note": "ReedStoneFood Compendium (secondary source); confirms cost '1W 1C' (both wood and clay required) and effect '1 food per improvement played'",
                },
                {
                    "url": "https://db.agricolajp.dev/AG2/card/A055/",
                    "language": "ja",
                    "checked_on": "2026-12-09",
                    "note": "AgricolaDB transcription of the official Japanese card text (2016 Revised Edition); cost wood 1 + clay 1 and self-inclusive effect wording",
                },
                {
                    "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                    "language": "en",
                    "checked_on": "2026-12-09",
                    "note": "Unofficial Compendium v4.1 A055 entry; Cost 1W 1C and English printed text (including this one)",
                },
            ],
            "tests": [
            case("A055-normal", {"food": 0}, {"play": "A055"}, {"food_delta": 1}),
            case("A055-other-improvement", {"food": 0}, {"play_improvement": "B037"},
                 {"food_delta": 1}),
            case("A055-not-triggered", {"food": 0}, {"play_occupation": "A086"},
                 {"food_delta": 0}),
        ],
    },
    "A068": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_fence_build", [gain("vegetable", 1)],
                   cond=[cond("fence_count_at_least_round")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each fence-building action where the number of fences built by that action is equal to or greater than the current round: gain 1 vegetable. The printed number is the count built by the triggering action, not the standing fence total; the trigger is the fence build itself, so Fencing and FarmRedevelopment fence building both fire.",
        "tests": [
            case("A068-normal", {"round": 4, "fences_built": 4}, {"build_fences": 4},
                 {"vegetable_delta": 1}),
            case("A068-boundary", {"round": 5, "fences_built": 5}, {"build_fences": 5},
                 {"vegetable_delta": 1}),
            case("A068-not-triggered", {"round": 5, "fences_built": 4}, {"build_fences": 4},
                 {"vegetable_delta": 0}),
        ],
    },
    "A077": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("clay", 1)]),
            effect("after_worker_space", [gain("clay", 2)],
                   cond=[cond("worker_space_used", space="pig_market"),
                         cond("any_player")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 1 clay on play; each Pig Market use by any player gives 2 clay.",
        "tests": [
            case("A077-normal", {"clay": 0}, {"play": "A077"}, {"clay_delta": 1}),
            case("A077-owner-uses", {"clay": 0}, {"owner_uses": "pig_market"},
                 {"clay_delta": 2}),
            case("A077-other-player", {"clay": 0}, {"other_player_uses": "pig_market"},
                 {"clay_delta": 2}),
            case("A077-not-triggered", {"clay": 0}, {"other_player_uses": "forest"},
                 {"clay_delta": 0}),
        ],
    },
    "A086": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [choice(options=[{"good": "wood", "amount": 1},
                                    {"good": "grain", "amount": 1}])],
                   optional=True, decision="owner"),
            effect("passive", [capacity(scope="room", animal_capacity=1, any_type=True)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Choice of 1 wood or 1 grain; each room holds 1 animal of any type."
                 + HOLDING_REVIEW_NOTES,
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("A086-normal", {"wood": 0, "grain": 0}, {"choose": "wood"},
                 {"wood_delta": 1, "grain_delta": 0}),
            case("A086-alt", {"wood": 0, "grain": 0}, {"choose": "grain"},
                 {"wood_delta": 0, "grain_delta": 1}),
            case("A086-capacity", {"rooms": 3}, {"play": "A086"}, {"animal_capacity": 3}),
            case("A086-default-choice-is-wood", {"wood": 0, "grain": 0},
                 {"play": "A086"},
                 {"wood_delta": 1, "grain_delta": 0,
                  "decision": "deterministic_default"},
                 notes="The engine resolves the wood/grain choice with the "
                       "deterministic default (first option = wood). A player-chosen "
                       "grain via a play-time pending is not implemented yet: "
                       "dispatch_play rejects play-time interrupts, so A086-alt "
                       "stays a spec-level contract for now."),
            case("A086-mixed-species-rooms", {"rooms": 2},
                 {"place_animals": {"sheep": 1, "boar": 1}},
                 {"animals_on_card": 2, "mixed_species": True},
                 notes="Each room holds 1 animal and different species may share "
                       "the card."),
            case("A086-room-growth-raises-capacity",
                 {"rooms": 2, "rooms_built": 1}, {"build_rooms": 1},
                 {"animal_capacity": 3},
                 notes="Capacity is recomputed from the live room count; building "
                       "a room raises it to 3."),
        ],
    },
    "A112": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("grain", 1)]),
            effect("harvest_field_phase", [gain("grain", per(count("grain_field"), 1))],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 1 grain on play; in each field phase harvest 1 extra grain per grain field.",
        "implementation_status": "tested",
        "tests": [
            case("A112-normal", {"grain": 0}, {"play": "A112"}, {"grain_delta": 1}),
            case("A112-harvest", {"grain_fields": 2}, {"harvest_field_phase": 1},
                 {"grain_delta": 2}),
            case("A112-zero", {"grain_fields": 0}, {"harvest_field_phase": 1},
                 {"grain_delta": 0}),
        ],
    },
    "A117": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("on_play", [gain("wood", per(count("improvement"), 1))]),
        ],
        "notes": "Gain 1 wood for each improvement already in front of the owner.",
        "tests": [
            case("A117-normal", {"improvements_played": 3}, {"play": "A117"},
                 {"wood_delta": 3}),
            case("A117-zero", {"improvements_played": 0}, {"play": "A117"},
                 {"wood_delta": 0}),
        ],
    },
    "A134": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("wood", 1), gain("clay", 1)]),
            effect("end_scoring", [points(per(count("pasture_at_max_capacity"), 1))],
                   freq="end_of_game", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Gain 1 wood and 1 clay on play; 1 point per pasture filled to capacity at scoring.",
        "implementation_status": "tested",
        "tests": [
            case("A134-normal", {"wood": 0, "clay": 0}, {"play": "A134"},
                 {"wood_delta": 1, "clay_delta": 1}),
            case("A134-scoring", {"pastures_at_capacity": 2}, {"end_scoring": True},
                 {"points_delta": 2}),
            case("A134-scoring-zero", {"pastures_at_capacity": 0}, {"end_scoring": True},
                 {"points_delta": 0}),
        ],
    },
    "A153": {
        "post": "played_area",
        "effects": [
            effect("after_animal_acquisition", [points(3)],
                   cond=[cond("animal_count_at_least", animal="boar", n=5)],
                   freq="once_per_game", dur="permanent"),
        ],
        "notes": "First time after playing that the owner has 5 wild boars: 3 points, once.",
        "implementation_status": "in_progress",
        "tests": [
            case("A153-normal", {"boar": 4}, {"acquire_boar": 1},
                 {"points_delta": 3}),
            case("A153-boundary", {"boar": 5}, {"acquire_boar": 0},
                 {"points_delta": 3}),
            case("A153-not-triggered", {"boar": 3}, {"acquire_boar": 1},
                 {"points_delta": 0}),
            case("A153-once", {"boar": 5, "already_scored": True},
                 {"acquire_boar": 1}, {"points_delta": 0}),
        ],
    },
    "A160": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [gain("food", 1), gain("wood", 1)],
                   cond=[cond("worker_space_used", space="traveling_players"),
                         cond("other_player_only")],
                   freq="every_use", dur="permanent"),
            effect("after_worker_space",
                   [exchange(give=[{"good": "food", "amount": 2}],
                             receive=[{"good": "vegetable", "amount": 1}])],
                   cond=[cond("worker_space_used", space="traveling_players"),
                         cond("other_player_only")],
                   optional=True, freq="every_use", dur="permanent", order=1,
                   decision="owner"),
        ],
        "notes": "When another player uses Traveling Players: 1 food and 1 wood; may then buy 1 vegetable for 2 food.",
        "tests": [
            case("A160-normal", {"food": 0, "wood": 0},
                 {"other_player_uses": "traveling_players"},
                 {"food_delta": 1, "wood_delta": 1}),
            case("A160-buy", {"food": 3},
                 {"other_player_uses": "traveling_players", "buy_vegetable": True},
                 {"food_delta": -1, "wood_delta": 1, "vegetable_delta": 1}),
            case("A160-not-triggered", {"food": 0, "wood": 0},
                 {"owner_uses": "traveling_players"}, {"food_delta": 0, "wood_delta": 0}),
        ],
    },
    "B001": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [gain("clay", 5),
                               action("renovation", must_pay_cost=True)]),
        ],
        "implementation_status": "implemented",
        "notes": "Gain 5 clay and a Renovation action; the renovation cost must still be paid.",
        "tests": [
            case("B001-normal", {"clay": 0}, {"play": "B001", "renovate": True},
                 {"clay_delta": 5, "renovation_granted": True, "post_play": "left_neighbor_hand"}),
            case("B001-no-renovate", {"clay": 0}, {"play": "B001", "renovate": False},
                 {"clay_delta": 5, "renovation_granted": False}),
        ],
    },
    "B004": {
        # Rule semantics verified via Unofficial Compendium v4.1 + Official Appendix.
        # Held as needs_resolution: accumulation-space headcount is not
        # exposed in PublicState / DispatchContext; decision deferred to Issue #347.
        "post": "left_neighbor_hand",
        "checked_on": "2026-12-13",
        "checked_by": "AI primary source comparison (Unofficial Compendium v4.1 + Official Appendix)",
        "extra_references": [
            {
                "url": "https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "Official Revised Edition Appendix PDF; defines accumulation spaces vs non-accumulation action spaces",
            },
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "Unofficial Compendium v4.1; confirms 1 wood per own person currently on accumulation spaces on play and pass to left neighbor",
            },
        ],
        "effects": [
            effect(
                "on_play",
                [gain("wood", per(count("person_on_accumulation_space"), 1))],
                optional=False,
                snap="before_effect",
            ),
        ],
        "notes": "Rule semantics resolved (2026-12-13): on play, gain 1 wood per own person currently placed on accumulation spaces (non-accumulation spaces do not count), then pass Wood Pile to the left neighbor's hand. 2026-12-29: the former Issue #347 hold is stale; the person_on_accumulation_space count is implemented and covered by the Rust scenario tests in src/card_events/b004_wood_pile_scenario_tests.rs.",
        "tests": [
            case("B004-normal", {"people_on_accumulation_spaces": 2}, {"play": "B004"},
                 {"wood_delta": 2, "post_play": "left_neighbor_hand"}),
            case("B004-zero", {"people_on_accumulation_spaces": 0}, {"play": "B004"},
                 {"wood_delta": 0, "post_play": "left_neighbor_hand"}),
            case("B004-non-accumulation-ignored",
                 {"people_on_accumulation_spaces": 1, "people_on_non_accumulation_spaces": 2},
                 {"play": "B004"},
                 {"wood_delta": 1, "post_play": "left_neighbor_hand"}),
        ],
    },
    "B005": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [gain(table("hand_occupation_count",
                               {"0-4": "stone", "5": "reed", "6": "clay", "7": "wood"}), 1)],
                   optional=False, snap="before_effect"),
        ],
        "notes": "0-4/5/6/7 occupations left in hand yield 1 stone/reed/clay/wood.",
        "implementation_status": "tested",
        "tests": [
            case("B005-normal", {"hand_occupations": 3}, {"play": "B005"}, {"stone_delta": 1}),
            case("B005-boundary-4", {"hand_occupations": 4}, {"play": "B005"},
                 {"stone_delta": 1}),
            case("B005-5", {"hand_occupations": 5}, {"play": "B005"}, {"reed_delta": 1}),
            case("B005-7", {"hand_occupations": 7}, {"play": "B005"}, {"wood_delta": 1}),
        ],
    },
    "B006": {
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [gain("stone", per(count("person"), 1))])],
        "notes": "Gain 1 stone per person in the owner's supply.",
        "implementation_status": "tested",
        "tests": [
            case("B006-normal", {"people": 3}, {"play": "B006"}, {"stone_delta": 3}),
            case("B006-boundary", {"people": 2}, {"play": "B006"}, {"stone_delta": 2}),
        ],
    },
    "B007": {
        "post": "left_neighbor_hand",
        "checked_on": "2026-12-14",
        "extra_references": [
            {
                "url": "https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf",
                "language": "en",
                "checked_on": "2026-12-14",
                "note": "Official 2016 Revised Edition Rules PDF p.2 major improvements supply board illustration confirming the 5 bottom-row major improvements (Clay Oven, Stone Oven, Joinery, Pottery, Basketmaker's Workshop)",
            },
        ],
        "effects": [
            effect("on_play", [gain("food", 2),
                               gain("food", per(count("major_improvement_bottom_row"), 1))]),
        ],
        "notes": "Gain 2 food plus 1 food per owned major improvement from the bottom row of the supply board (Clay Oven, Stone Oven, Joinery, Pottery, Basketmaker's Workshop per Official 2016 Rules PDF p.2); pass left after playing.",
        "implementation_status": "tested",
        "tests": [
            case("B007-normal", {"major_bottom_row": 2}, {"play": "B007"}, {"food_delta": 4}),
            case("B007-zero", {"major_bottom_row": 0}, {"play": "B007"}, {"food_delta": 2}),
        ],
    },
    "B009": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [choice(options=[{"kind": "gain", "good": "reed", "amount": 1},
                                    {"kind": "exchange",
                                     "give": [{"good": "reed", "amount": 1}],
                                     "receive": [{"good": "cattle", "amount": 1}]}])],
                   optional=True, decision="owner"),
        ],
        "notes": "Gain 1 reed, or exchange 1 reed for 1 cattle; pass left.",
        "implementation_status": "tested",
        "tests": [
            case("B009-normal", {"reed": 0}, {"play": "B009", "choose": "gain_reed"},
                 {"reed_delta": 1}),
            case("B009-exchange", {"reed": 1}, {"play": "B009", "choose": "exchange_cattle"},
                 {"reed_delta": -1, "cattle_delta": 1}),
        ],
    },
    "B016": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("food", 1)]),
            effect("after_renovation", [stable(1, wood_cost=0)],
                   optional=True, freq="every_use", dur="permanent", order=1,
                   decision="owner"),
        ],
        "notes": "Gain 1 food on play; each renovation may add a stable without paying wood. Both effects are implemented: the on-play food gain and optional free stable after renovation.",
        "implementation_status": "implemented",
        "tests": [
            case("B016-normal", {"food": 0}, {"play": "B016"}, {"food_delta": 1}),
            case("B016-renovate", {"stables": 0}, {"renovate": 1, "build_stable": True},
                 {"stables_delta": 1, "wood_delta": 0}),
            case("B016-not-triggered", {"stables": 0}, {"renovate": 1, "build_stable": False},
                 {"stables_delta": 0}),
        ],
    },
    "B025": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("food", 1)]),
            effect("after_occupation", [action("bake_bread")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 1 food on play; each occupation played grants an extra Bake Bread action.",
        "tests": [
            case("B025-normal", {"food": 0}, {"play": "B025"}, {"food_delta": 1}),
            case("B025-occupation", {"bread_oven": True}, {"play_occupation": "A086"},
                 {"bake_bread_granted": True}),
        ],
    },
    "B033": {
        "post": "played_area",
        "effects": [
            effect("on_play", [points(per(remaining_rounds(), 1))]),
            effect("passive", [special("forbid_renovation")],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Gain 1 point per complete round left; may no longer renovate.",
        "implementation_status": "tested",
        "tests": [
            case("B033-normal", {"remaining_rounds": 4}, {"play": "B033"},
                 {"points_delta": 4}),
            case("B033-boundary", {"remaining_rounds": 0}, {"play": "B033"},
                 {"points_delta": 0}),
            case("B033-renovation", {"renovations_left": 1}, {"renovate": 1},
                 {"renovation_allowed": False}),
        ],
    },
    "B037": {
        "post": "played_area",
        "effects": [effect("on_play", [gain("food", 1)])],
        "notes": "Gain 1 food on play; printed 3 points and requires 6 field tiles plus all animal types (both enforced).",
        "implementation_status": "tested",
        "tests": [
            case("B037-normal", {"food": 0}, {"play": "B037"}, {"food_delta": 1}),
            case("B037-not-triggered", {"field_tiles": 5, "animal_types": 3},
                 {"play": "B037"}, {"play_rejected": True}),
        ],
    },
    "B054": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("food", 2)]),
            effect("after_sow", [gain("food", per(count("stable"), 1))],
                   cond=[cond("sow_unconditional")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 2 food on play; after each unconditional Sow get 1 food per stable. Both halves are implemented: the on-play gain with OnPlayGain and the after_sow per-stable gain with the dedicated AfterSowGainPerStable variant fired from the engine's sow sites (EventKind::AfterSow); zero stables grant nothing (tests/b_ch01_remaining_effects.rs).",
        "implementation_status": "tested",
        "tests": [
            case("B054-normal", {"food": 0}, {"play": "B054"}, {"food_delta": 2}),
            case("B054-sow", {"stables": 3}, {"sow": 1}, {"food_delta": 3}),
            case("B054-zero-stables", {"stables": 0}, {"sow": 1}, {"food_delta": 0}),
        ],
    },
    "B058": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("food", 1)]),
            effect("harvest_field_phase",
                   [gain("food", per(count("vegetable_taken_from_field"), 1))],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 1 food on play; each vegetable taken from a field in the field phase gives 1 extra food.",
        "implementation_status": "implemented",
        "tests": [
            case("B058-normal", {"food": 0}, {"play": "B058"}, {"food_delta": 1}),
            case("B058-harvest", {"vegetables_from_fields": 2}, {"harvest_field_phase": 1},
                 {"food_delta": 2}),
            case("B058-zero", {"vegetables_from_fields": 0}, {"harvest_field_phase": 1},
                 {"food_delta": 0}),
        ],
    },
    "B059": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [gain("food", {"op": "if_else",
                                  "args": [{"op": "played_on_space",
                                            "args": ["major_improvement"]}, 4, 2]})]),
        ],
        "notes": "4 food if played on the Major Improvement action space, otherwise 2 food.",
        "tests": [
            case("B059-normal", {"played_on_space": "major_improvement"}, {"play": "B059"},
                 {"food_delta": 4}),
            case("B059-other", {"played_on_space": "minor_improvement"}, {"play": "B059"},
                 {"food_delta": 2}),
        ],
    },
    "B071": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("food", 1), gain("grain", 1), gain("vegetable", 1)],
                   cond=[cond("harvests_equal_occupations")]),
        ],
        "notes": "If completed harvests equal occupations played: 1 food, 1 grain and 1 vegetable.",
        "implementation_status": "tested",
        "tests": [
            case("B071-normal", {"completed_harvests": 2, "occupations_played": 2},
                 {"play": "B071"},
                 {"food_delta": 1, "grain_delta": 1, "vegetable_delta": 1}),
            case("B071-not-triggered", {"completed_harvests": 2, "occupations_played": 1},
                 {"play": "B071"}, {"food_delta": 0, "grain_delta": 0, "vegetable_delta": 0}),
        ],
    },
    "B073": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [gain(table("room_count", {"2": "vegetable", "3": "food",
                                              "4": "grain", "5": "vegetable"}), 1)],
                   cond=[cond("room_count_in", values=[2, 3, 4, 5])]),
        ],
        "notes": "Exactly 2/3/4/5 rooms yield 1 vegetable/food/grain/vegetable.",
        "implementation_status": "tested",
        "tests": [
            case("B073-normal", {"rooms": 3}, {"play": "B073"}, {"food_delta": 1}),
            case("B073-4", {"rooms": 4}, {"play": "B073"}, {"grain_delta": 1}),
            case("B073-not-triggered", {"rooms": 6}, {"play": "B073"},
                 {"food_delta": 0, "grain_delta": 0, "vegetable_delta": 0}),
        ],
    },
    "B088": {
        "post": "played_area",
        # Held as needs_resolution (2026-12-18 rule decision, option A):
        # the follow-up Build Fences grant waits for the shared grant_action
        # base (PendingKind::GrantAction BuildFences, PR #917); fence-edge
        # selection is a player decision an immediate effect cannot express.
        "status": "needs_resolution",
        "unresolved": [
            "effects[0].steps[1] grant_action build_fences: deferred until the shared grant_action base (PendingKind::GrantAction BuildFences, PR #917) lands in main; fence-edge selection is a player decision that an immediate effect cannot express, so this PR implements only the free-renovate step and the card has no src/cards definition yet (implementation stays not_started). Sources: printed card text (ledger card_text, agricola.cloudfree.jp ?p=3169); project rule decision 2026-12-18 option A (commonization-first)."
        ],
        "effects": [
            effect("on_play",
                   [renovate(free_building_resources=True),
                    action("build_fences")],
                   cond=[cond("room_count", n=2)],
                   optional=True, decision="owner"),
        ],
        "notes": "If the house has exactly 2 rooms: renovate without building resources, then Build Fences.",
        "tests": [
            case("B088-normal", {"house": "wood", "rooms": 2}, {"play": "B088"},
                 {"house": "clay", "building_resources_spent": 0,
                  "build_fences_granted": True}),
            case("B088-not-triggered", {"house": "wood", "rooms": 3}, {"play": "B088"},
                 {"house": "wood", "build_fences_granted": False}),
        ],
    },
    "B103": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("wood", 1), gain("reed", 1)]),
            effect("after_improvement_declined",
                   [gain("food", 1)],
                   cond=[cond("declined_improvement", kind="minor")],
                   optional=True, freq="every_use", dur="permanent", order=1,
                   decision="owner"),
            effect("after_improvement_declined",
                   [gain("vegetable", 1)],
                   cond=[cond("declined_improvement", kind="major")],
                   optional=True, freq="every_use", dur="permanent", order=2,
                   decision="owner"),
        ],
        "notes": ("Gain 1 wood and 1 reed on play (implemented). Declining the Meeting Place (Minor-only) or "
                  "Major Improvement (Major-or-Minor) action gives 1 food / 1 vegetable via the owner-side decline rule "
                  "registered on play (implemented). Held: the other ways of receiving a Minor/Major improvement action "
                  "(e.g. A023/A095 and other card-granted improvement actions) do not yet offer the decline; the "
                  "decline choice is only offered on the two action spaces. Not a claim for those sources."),
        "implementation_status": "in_progress",
        "tests": [
            case("B103-normal", {"wood": 0, "reed": 0}, {"play": "B103"},
                 {"wood_delta": 1, "reed_delta": 1}),
            case("B103-minor", {"declined": "minor"}, {"decline_improvement": "minor"},
                 {"food_delta": 1}),
            case("B103-major", {"declined": "major"}, {"decline_improvement": "major"},
                 {"vegetable_delta": 1}),
            case("B103-not-triggered", {"declined": None}, {"use_space": "forest"},
                 {"food_delta": 0, "vegetable_delta": 0}),
        ],
    },
    "C004": {
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [gain("wood", per(count("occupation"), 1))])],
        "notes": "Gain 1 wood for each occupation already in front of the owner.",
        "implementation_status": "tested",
        "tests": [
            case("C004-normal", {"occupations_played": 3}, {"play": "C004"},
                 {"wood_delta": 3}),
            case("C004-zero", {"occupations_played": 0}, {"play": "C004"},
                 {"wood_delta": 0}),
        ],
    },
    "A013": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("clay", 3)]),
            effect("on_play", [renovate(free_building_resources=True)],
                   optional=True, order=1, decision="owner"),
        ],
        "notes": "Gain 3 clay; immediately after, may renovate without paying building resources.",
        "implementation_status": "implemented",
        "tests": [
            case("A013-normal", {"clay": 0}, {"play": "A013", "renovate": True},
                 {"clay_delta": 3, "house": "clay", "building_resources_spent": 0}),
            case("A013-no-renovate", {"clay": 0}, {"play": "A013", "renovate": False},
                 {"clay_delta": 3, "house": "wood"}),
        ],
    },
    "A017": {
        "post": "played_area",
        "effects": [
            effect("after_animal_accommodation", [plow(1)],
                   cond=[cond("all_accumulated_animals_accommodated")],
                   optional=True, freq="once_per_game", dur="permanent", decision="owner"),
        ],
        "implementation_status": "tested",
        "notes": "Once: after accommodating all animals taken from an accumulation space, plow 1 field. Live play is verified by tests/plow_field_foundation.rs and the Web cases in #1737: all accumulated animals must be accommodated before this owner’s once-only optional plow.",
        "tests": [
            case("A017-normal", {"animals_pending": 2, "capacity": 2},
                 {"accommodate_accumulation_animals": True}, {"fields_delta": 1}),
            case("A017-not-triggered", {"animals_pending": 2, "capacity": 1},
                 {"accommodate_accumulation_animals": False}, {"fields_delta": 0}),
            case("A017-once", {"already_used": True, "animals_pending": 2, "capacity": 2},
                 {"accommodate_accumulation_animals": True}, {"fields_delta": 0}),
        ],
    },
    "A027": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("wood", 2)]),
            effect("on_play", [special("build_improvement",
                                       options=["clay_oven", "stone_oven"],
                                       cost=[{"good": "clay", "amount": 1},
                                             {"good": "stone", "amount": 1}])],
                   optional=True, order=1, decision="owner"),
        ],
        "notes": "Gain 2 wood; may immediately build Clay Oven or Stone Oven for 1 clay and 1 stone.",
        "tests": [
            case("A027-normal", {"wood": 0, "clay": 1, "stone": 1},
                 {"play": "A027", "build": "clay_oven"},
                 {"wood_delta": 2, "clay_delta": -1, "stone_delta": -1,
                  "improvement_built": "clay_oven"}),
            case("A027-declined", {"wood": 0}, {"play": "A027", "build": None},
                 {"wood_delta": 2, "improvement_built": None}),
        ],
    },
    "A056": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [exchange(give=[{"good": "wood", "amount": 2}],
                             receive=[{"good": "food", "amount": 3}],
                             return_to="accumulation_space")],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After a wood accumulation space: may exchange 2 wood for 3 food and return the wood there.",
        "tests": [
            case("A056-normal", {"wood": 2}, {"use_space": "forest", "exchange": True},
                 {"wood_delta": -2, "food_delta": 3, "space_wood_delta": 2}),
            case("A056-not-triggered", {"wood": 2}, {"use_space": "clay_pit", "exchange": True},
                 {"wood_delta": 0, "food_delta": 0}),
        ],
    },
    "A057": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [gain("food", threshold_table("sheep", [(1, 2), (3, 3), (4, 4)]))]),
            effect("on_play",
                   [gain("food", threshold_table("cattle", [(1, 2), (2, 3), (3, 4)]))],
                   order=1),
        ],
        "notes": "1/3/4+ sheep give 2/3/4 food and 1/2/3+ cattle give 2/3/4 food. Apply only the highest tier for each species. A space with a stable is not unused.",
        "tests": [
            case("A057-normal", {"sheep": 3, "cattle": 2}, {"play": "A057"},
                 {"food_delta": 6}),
            case("A057-boundary", {"sheep": 1, "cattle": 1}, {"play": "A057"},
                 {"food_delta": 4}),
            case("A057-four-unused", {"unused_farmyard_spaces": 4, "wood": 2},
                 {"play": "A057"}, {"legal": True, "wood_delta": -2}),
            case("A057-three-unused", {"unused_farmyard_spaces": 3, "wood": 2},
                 {"play": "A057"}, {"legal": False, "wood_delta": 0}),
            case("A057-zero", {"sheep": 0, "cattle": 0}, {"play": "A057"},
                 {"food_delta": 0}),
        ],
    },
    "A108": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [exchange(give=[{"good": "wood", "amount": 1}],
                             receive=[{"good": "food", "amount": 2}],
                             return_to="accumulation_space")],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After a wood accumulation space: may exchange 1 wood for 2 food and return the wood there.",
        "tests": [
            case("A108-normal", {"wood": 1}, {"use_space": "copse", "exchange": True},
                 {"wood_delta": -1, "food_delta": 2, "space_wood_delta": 1}),
            case("A108-not-triggered", {"wood": 1}, {"use_space": "fishing", "exchange": True},
                 {"wood_delta": 0, "food_delta": 0}),
        ],
    },
    "A120": {
        "post": "played_area",
        "effects": [
            effect("after_renovation",
                   [special("place_on_round_spaces", good="clay", amount=2, rounds=5)],
                   cond=[cond("house_is", house="wood", negate=True)],
                   freq="once_per_game", dur="permanent",
                   notes="Only when a wooden house becomes non-wooden; an upgrade from clay to stone does not qualify."),
            effect("on_play",
                   [special("place_on_round_spaces", good="clay", amount=2, rounds=5)],
                   cond=[cond("house_is", house="wood", negate=True)],
                   freq="once_per_game", dur="permanent", order=1,
                   notes="Schedule immediately if the owner already lives in clay or stone."),
            effect("round_start", [gain("clay", 2)],
                   cond=[cond("round_space_has_placed_good", good="clay")],
                   freq="every_round", dur="permanent", order=2),
        ],
        "notes": "Once the house is no longer wooden: place 2 clay on each of the next 5 round spaces and collect it at those round starts.",
        "implementation_status": "tested",
        "tests": [
            case("A120-normal", {"house": "wood", "round": 5},
                 {"renovate_to": "clay"},
                 {"round_spaces_marked": 5, "placed_good": "clay", "placed_amount": 2}),
            case("A120-play-after-renovation", {"house": "clay", "round": 11},
                 {"play": "A120"},
                 {"round_spaces": [12, 13, 14], "placed_good": "clay", "placed_amount": 2}),
            case("A120-round", {"placed_rounds": [6, 7]}, {"start_round": 6},
                 {"clay_delta": 2}),
            case("A120-not-triggered", {"house": "wood", "round": 5},
                 {"renovate_to": "wood"}, {"round_spaces_marked": 0}),
        ],
    },
    "A139": {
        "post": "played_area",
        "effects": [
            effect("on_play", [action("major_improvement", only="fireplace")]),
            effect("after_worker_space", [gain("food", 1)],
                   cond=[cond("worker_space_used", space="hollow")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain a Major Improvement action restricted to a Fireplace; each Hollow use gives 1 food.",
        "implementation_status": "tested",
        "tests": [
            case("A139-normal", {"food": 0}, {"play": "A139"},
                 {"major_improvement_granted": True, "only": "fireplace"}),
            case("A139-hollow", {"food": 0}, {"use_space": "hollow"}, {"food_delta": 1}),
            case("A139-not-triggered", {"food": 0}, {"use_space": "forest"},
                 {"food_delta": 0}),
        ],
    },
    "B002": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("fence_pasture", spaces=1, wood_cost=0,
                                       must_be_adjacent_if_existing=True)]),
        ],
        "notes": "Immediately fence a 1-space pasture without paying wood. If you already have a pasture, the new one must touch an existing pasture. Pass the card left.",
        "implementation_status": "implemented",
        "tests": [
            case("B002-normal", {"pastures": 1, "wood": 0},
                 {"play": "B002", "space": "meeting_place"},
                 {"pastures_delta": 1, "wood_delta": 0,
                  "adjacent_to_existing": True, "post_play": "left_neighbor_hand"},
                 scope="integration"),
            case("B002-no-pasture", {"pastures": 0, "wood": 0},
                 {"play": "B002", "space": "meeting_place"},
                 {"pastures_delta": 1, "wood_delta": 0,
                  "post_play": "left_neighbor_hand"},
                 scope="integration"),
        ],
    },
    "B105": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("gain_each_with_at_least",
                                       goods=["food", "grain", "vegetable", "reed", "wood"],
                                       threshold=2, amount=1)]),
        ],
        "notes": "Gain 1 of each of food, grain, vegetable, reed and wood that the owner already has at least 2 of.",
        "implementation_status": "tested",
        "tests": [
            case("B105-normal", {"food": 2, "grain": 1, "vegetable": 3, "reed": 2, "wood": 0},
                 {"play": "B105"},
                 {"food_delta": 1, "grain_delta": 0, "vegetable_delta": 1,
                  "reed_delta": 1, "wood_delta": 0}),
            case("B105-zero", {"food": 0, "grain": 0, "vegetable": 0, "reed": 0, "wood": 0},
                 {"play": "B105"}, {"food_delta": 0, "wood_delta": 0}),
            case("B105-boundary", {"food": 2}, {"play": "B105"}, {"food_delta": 1}),
        ],
    },
    "B117": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 B117 entry predates 2018-11-04 update; immediate 1 wood on play confirmed per PR #654 (PlayAgricola id=8900, BGA wiki).",
            },
            {
                "url": "http://playagricola.com/Agricola/Cards/index.php?id=8900",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "PlayAgricola card DB (id=8900, 2018-11-04 update): confirms immediate 1 wood when played (PR #654).",
            },
        ],
        "effects": [
            effect("on_play", [gain("wood", 1)]),
            effect("after_work_phase", [gain("wood", 1)],
                   cond=[cond("resource_greater_than", good="stone", than="clay")],
                   freq="every_round", dur="permanent", order=1),
        ],
        "notes": "Gain 1 wood; after each work phase with more stone than clay in supply, gain 1 wood. Both halves are implemented: the on-play gain with OnPlayGain and the end-of-work-phase gain with the dedicated AfterWorkPhaseGainIfResourceGreaterThan variant fired for every player once the round's worker quota is filled (EventKind::WorkPhaseEnd); equal counts never fire (tests/b_ch01_remaining_effects.rs).",
        "implementation_status": "tested",
        "tests": [
            case("B117-normal", {"wood": 0}, {"play": "B117"}, {"wood_delta": 1}),
            case("B117-work-phase", {"stone": 3, "clay": 2}, {"end_work_phase": True},
                 {"wood_delta": 1}),
            case("B117-not-triggered", {"stone": 2, "clay": 2}, {"end_work_phase": True},
                 {"wood_delta": 0}),
        ],
    },
    "B141": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [choice(options=[
                       {"kind": "exchange", "give": [{"good": "clay", "amount": 0}],
                        "receive": [{"good": "grain", "amount": 1}]},
                       {"kind": "exchange", "give": [{"good": "clay", "amount": 1}],
                        "receive": [{"good": "grain", "amount": 2}]},
                       {"kind": "exchange", "give": [{"good": "clay", "amount": 3}],
                        "receive": [{"good": "grain", "amount": 3}]},
                   ])],
                   optional=True, decision="owner"),
            effect("passive", [special("count_as_field", amount=1)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Exchange 0/1/3 clay for 1/2/3 grain; the card itself counts as 1 field.",
        "tests": [
            case("B141-normal",
                 {"clay": 3, "trigger": "on_play", "frequency": "once_per_play",
                  "min_players": 3, "owner_scope": "owner"},
                 {"play": "B141", "choose": 3},
                 {"clay_delta": -3, "grain_delta": 3, "field_count_delta": 1,
                  "optional": True, "decision_owner": "owner"}),
            case("B141-free",
                 {"clay": 0, "trigger": "on_play", "frequency": "once_per_play",
                  "min_players": 3, "owner_scope": "owner"},
                 {"play": "B141", "choose": 0},
                 {"clay_delta": 0, "grain_delta": 1, "optional": True,
                  "decision_owner": "owner"}),
            case("B141-not-triggered",
                 {"clay": 3, "trigger": "on_play", "frequency": "once_per_play",
                  "min_players": 3, "owner_scope": "owner"},
                 {"play": "B141", "choose": None},
                 {"clay_delta": 0, "grain_delta": 0, "optional": True,
                  "decision_owner": "owner"}),
        ],
    },
    "B148": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("sheep", 1)]),
            effect("passive", [capacity(scope="occupation", animal="sheep", animal_capacity=1)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Gain 1 sheep; each occupation in front of the owner holds 1 sheep."
                 + HOLDING_REVIEW_NOTES,
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("B148-normal", {"sheep": 0}, {"play": "B148"}, {"sheep_delta": 1}),
            case("B148-capacity", {"occupations_played": 3}, {"play": "B148"},
                 {"sheep_capacity": 3}),
            case("B148-onplay-sheep-enters-own-holding",
                 {"occupations_played": 1}, {"play": "B148"},
                 {"sheep_delta": 1, "sheep_on_card": 1},
                 notes="The on-play sheep is accommodated on the card's own "
                       "holding (1 occupation in front = 1 slot); with no free "
                       "slot anywhere the sheep is not gained."),
            case("B148-occupation-growth-raises-capacity",
                 {"occupations_played": 1, "occupations_added": 1},
                 {"play_occupation": 1}, {"sheep_capacity": 2},
                 notes="Capacity is recomputed from the live occupation count; "
                       "playing another occupation raises it to 2."),
        ],
    },
    "B151": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("stone", 1)]),
            effect("passive", [special("ignore_occupation", except_space="meeting_place")],
                   cond=[cond("house_is", house="wood"), cond("room_count", n=2)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Gain 1 stone; while living in a 2-room wooden house all action spaces except Meeting Place count as unoccupied. Both halves are implemented behind a MinimumPlayers(4) guard: the on-play gain with OnPlayGain and the passive occupancy rule with PassiveRule::IgnoreOccupationExceptMeetingPlace, read live by the engine's availability gates; a 3-room house closes the spaces again (tests/b_ch01_remaining_effects.rs).",
        "implementation_status": "tested",
        "tests": [
            case("B151-normal", {"stone": 0}, {"play": "B151"}, {"stone_delta": 1}),
            case("B151-passive", {"house": "wood", "rooms": 2, "space_occupied": True},
                 {"use_space": "forest"}, {"action_allowed": True}),
            case("B151-not-triggered", {"house": "wood", "rooms": 3, "space_occupied": True},
                 {"use_space": "forest"}, {"action_allowed": False}),
        ],
    },
    "B154": {
        "post": "played_area",
        "effects": [
            effect("after_animal_acquisition", [points(3), gain("food", 2)],
                   cond=[cond("animal_count_at_least", animal="sheep", n=7)],
                   freq="once_per_game", dur="permanent"),
        ],
        "notes": "Playable only with fewer than 7 sheep; once at 7 sheep gain 3 points and 2 food. The prerequisite matches the ledger entry 羊7頭未満.",
        "implementation_status": "tested",
        "tests": [
            case("B154-normal", {"sheep": 6}, {"acquire_sheep": 1},
                 {"points_delta": 3, "food_delta": 2}),
            case("B154-boundary", {"sheep": 7}, {"acquire_sheep": 0},
                 {"points_delta": 3, "food_delta": 2}),
            case("B154-not-triggered", {"sheep": 5}, {"acquire_sheep": 1},
                 {"points_delta": 0, "food_delta": 0}),
            case("B154-once", {"sheep": 7, "already_scored": True}, {"acquire_sheep": 1},
                 {"points_delta": 0, "food_delta": 0}),
        ],
    },
    "C001": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("rebuild_fences", add_up_to=3, keep_animals=True)]),
        ],
        "notes": "Raze all fences, add up to 3 fences from supply and rebuild; animals are kept; pass left.",
        "tests": [
            case("C001-normal", {"fences_built": 5, "fences_in_supply": 4}, {"play": "C001"},
                 {"fences_built": 8, "fences_in_supply": 1, "animals_lost": 0}),
            case("C001-boundary", {"fences_built": 2, "fences_in_supply": 1}, {"play": "C001"},
                 {"fences_built": 3, "fences_in_supply": 0}),
        ],
    },
    "C002": {
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [stable(1, wood_cost=0)])],
        "notes": "Build 1 stable for free (the card cost is still paid); pass left.",
        "implementation_status": "in_progress",
        "tests": [
            case("C002-normal", {"stables": 0, "wood": 0}, {"play": "C002"},
                 {"stables_delta": 1, "wood_delta": 0,
                  "post_play": "left_neighbor_hand"}),
            case("C002-cost-check", {"wood": 0, "stables": 0}, {"play": "C002"},
                 {"play_legal": False, "stables_delta": 0},
                 "legal_play", "Costs 1 wood to play."),
        ],
    },
    "C005": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [gain("clay", per(count("clay_room"), 1)),
                               gain("clay", per(count("major_improvement"), 1))]),
        ],
        "notes": "Gain 1 clay per clay room and 1 clay per major improvement owned; pass left. 2026-12-29: the former Issue #349 count-semantics hold is stale; the print and the implementation count only owned major improvements (CountKind::MajorImprovements in src/cards/band_c.rs).",
        "implementation_status": "tested",
        "tests": [
            case("C005-normal", {"clay_rooms": 2, "major_improvements": 1},
                 {"play": "C005"}, {"clay_delta": 3}),
            case("C005-zero", {"clay_rooms": 0, "major_improvements": 0},
                 {"play": "C005"}, {"clay_delta": 0}),
        ],
    },
    "C007": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [choice(options=[{"kind": "gain", "good": "food", "amount": 3},
                                    {"kind": "gain", "good": "food",
                                     "amount": per(count("sheep"), 1)}])],
                   optional=True, decision="owner"),
        ],
        "notes": "Gain 3 food or 1 food per sheep owned (sheep are kept); pass left.",
        "implementation_status": "tested",
        "tests": [
            case("C007-flat", {"sheep": 1}, {"play": "C007", "choose": "flat"},
                 {"food_delta": 3, "sheep_delta": 0}),
            case("C007-per-sheep", {"sheep": 4}, {"play": "C007", "choose": "per_sheep"},
                 {"food_delta": 4, "sheep_delta": 0}),
            case("C007-zero-sheep", {"sheep": 0}, {"play": "C007", "choose": "per_sheep"},
                 {"food_delta": 0}),
        ],
    },
    "C008": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("add_good_to_single_good_fields",
                                       amount=1, same_type=True)]),
        ],
        "notes": "Each field holding exactly 1 good immediately gets 1 more good of the same type; pass left.",
        "tests": [
            case("C008-normal", {"fields_with_one_good": 2}, {"play": "C008"},
                 {"goods_added": 2}),
            case("C008-zero", {"fields_with_one_good": 0}, {"play": "C008"},
                 {"goods_added": 0}),
        ],
    },
    "C017": {
        "post": "played_area",
        "effects": [effect("on_play", [plow(1, adjacent=False)])],
        "notes": "Immediately plow 1 field; it needs no adjacency to another field.",
        "implementation_status": "tested",
        "tests": [
            case("C017-normal", {"fields": 3}, {"play": "C017"},
                 {"fields_delta": 1, "adjacency_required": False}),
            case("C017-prereq-fail", {"fields": 2}, {"play": "C017"},
                 {"play_legal": False, "fields_delta": 0},
                 "legal_play", "Prerequisite requires at least 3 fields."),
        ],
    },
    "C026": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("food", 2)]),
            effect("after_worker_space", [action("bake_bread")],
                   cond=[cond("worker_space_used", spaces=["farmland", "cultivation"])],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Gain 2 food; after Farmland or Cultivation get an additional Bake Bread action.",
        "implementation_status": "implemented",
        "tests": [
            case("C026-normal", {"food": 0}, {"play": "C026"}, {"food_delta": 2}),
            case("C026-bake", {"bread_oven": True}, {"use_space": "farmland"},
                 {"bake_bread_granted": True}),
            case("C026-not-triggered", {"bread_oven": True}, {"use_space": "forest"},
                 {"bake_bread_granted": False}),
        ],
    },
    "C083": {
        "post": "played_area",
        "effects": [effect("on_play", [gain("cattle", 2)])],
        "notes": "Gain 2 cattle on play; the card prints -3 points.",
        "implementation_status": "implemented",
        "tests": [
            case("C083-normal", {"cattle": 0}, {"play": "C083"}, {"cattle_delta": 2}),
            case("C083-capacity-full", {"cattle": 0, "free_cattle_capacity": 0},
                 {"play": "C083"}, {"cattle_delta": 0, "play_rejected": True}),
        ],
    },
    "C086": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("grain", 1)]),
            effect("passive", [capacity(scope="grain_in_supply", animal_capacity=1,
                                        any_type=True)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Gain 1 grain; each grain in supply can hold 1 animal of any type."
                 + HOLDING_REVIEW_NOTES,
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("C086-normal", {"grain": 0}, {"play": "C086"}, {"grain_delta": 1}),
            case("C086-capacity", {"grain": 3}, {"play": "C086"}, {"animal_capacity": 3}),
            case("C086-grain-payment-shrinks-capacity",
                 {"grain": 2, "animals_on_card": 2}, {"spend_grain": 1},
                 {"animal_capacity": 1, "excess_returned": 1},
                 notes="Paying grain (sow/bake/feed) shrinks the space immediately; "
                       "the surplus animal is returned at the next transaction "
                       "boundary."),
            case("C086-animals-count-as-farm-accommodated",
                 {"grain": 1}, {"count_animals": True},
                 {"counts_for_scoring": True, "counts_for_feeding": True,
                  "counts_for_prerequisites": True},
                 notes="Animals kept on this card count in Player::animal_count "
                       "and animal_total like farm animals: scoring categories, "
                       "feeding and prerequisites all use the same route."),
        ],
    },
    "C095": {
        "post": "played_area",
        # Keep generated status aligned with the implemented Rust definition.
        "implementation_status": "implemented",
        "effects": [
            effect("on_play", [special("build_improvement", options=["basketmakers_workshop"],
                                       cost=[{"good": "stone", "amount": 1},
                                             {"good": "reed", "amount": 1}])]),
        ],
        "notes": "Immediately build the Basketmaker's Workshop major improvement for 1 stone and 1 reed.",
        "tests": [
            case("C095-normal", {"stone": 1, "reed": 1}, {"play": "C095"},
                 {"stone_delta": -1, "reed_delta": -1,
                  "improvement_built": "basketmakers_workshop"}),
            case("C095-not-triggered", {"stone": 0, "reed": 1}, {"play": "C095"},
                 {"improvement_built": None}),
        ],
    },
# --- C-band remainder: C071-C087 (the C-band ids that still lacked a spec) ---
    # Fetched 2026-11-30 from the third-party BGA wiki card pages cited in the base
    # ledger (agricola.cloudfree.jp) and reduced to the documented effect vocabulary.
    "C071": {
        "post": "played_area",
        "checked_on": "2026-12-26",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "Unofficial Compendium v4.1 C071 entry: in the breeding phase of each harvest, getting newborn animals of at least two types grants an immediate Sow action; newborns must be accommodated to count (no cooking during breeding phase)",
            },
        ],
        "effects": [
            effect(
                "harvest_breeding_phase",
                [action("sow", timing="immediately_in_breeding_phase")],
                cond=[cond("animal_types_bred_at_least", n=2, at_least_types=2, counting_only="accommodated_newborns")],
                optional=True,
                freq="once_per_breeding_phase",
                dur="instant",
                snap="after_event",
                decision="owner",
                notes="At least two distinct livestock types actually accommodated (kept) as newborns in this breeding phase grant an immediate optional standard Sow action. Newborns returned to supply because nothing can accommodate them do not count; no cooking during breeding. In Round 14 the Sow still plants for final scoring.",
            ),
        ],
        "notes": "Effect: in the breeding phase of each harvest, if newborns of at least 2 distinct animal types are accommodated (kept), the owner immediately gets an optional standard Sow action. Cost free, 0 VP, no prerequisite, played area. Rulings (docs/rule-decisions md sec.4): Sow executes immediately in that breeding phase (not deferred); legal in Round 14 final harvest for scoring; only accommodated newborns count (no cooking during breeding). Sources: ledger card_text (primary transcription), unofficial Compendium v4.1 and BGA wiki (secondary, agree). Implementation: src/cards/per_card/c071.rs (effects: []) with harvest offer in src/harvest.rs and apply_c071_sow_offer. Eligibility 2/3/4 yes.",
        "status": "bga_checked",
        "unresolved": [],
        "tests": [
            case("C071-normal",
                 {"sheep": 2, "boar": 2, "accommodated_newborn_types": 2, "empty_fields": 1, "grain": 1},
                 {"run_harvest_breeding_phase": True},
                 {"sow_action_granted": True},
                 notes="Receiving accommodated newborns of at least 2 distinct animal types in the breeding phase grants an immediate optional Sow action."),
            case("C071-one-type-only",
                 {"sheep": 2, "boar": 1, "accommodated_newborn_types": 1},
                 {"run_harvest_breeding_phase": True},
                 {"sow_action_granted": False},
                 notes="Only 1 animal type breeds; Slurry does not trigger."),
            case("C071-no-capacity-second-type",
                 {"sheep": 2, "boar": 2, "accommodated_newborn_types": 1},
                 {"run_harvest_breeding_phase": True},
                 {"sow_action_granted": False},
                 notes="Compendium v4.1: if the second animal type's newborn cannot be accommodated, you do not receive it and Slurry does not trigger."),
            case("C071-timing-pending", {}, {"play": "C071"},
                 {"sow_action_granted": True},
                 notes="Implemented (Issue #3365): the breeding-phase Sow window opens when at least two distinct newborn types are accommodated; the owner may accept (sow an offered planting) or decline. See c071_two_kept_types_grant_and_resolve_the_sow."),
        ],
    },
    "C072": {
        "post": "played_area",
        # Keep generated status aligned with the implemented Rust definition.
        "implementation_status": "tested",
        "effects": [
            effect("on_play", [special("run_field_phase", only_owner=True)], order=0),
            effect("on_play", [action("major_or_minor_improvement")], order=1),
        ],
        "notes": "On play: immediately run the field phase of a harvest for your own farm, then gain a Major or Minor Improvement action. The immediate field phase is the phase itself (harvest-field card effects, crop yields, field stones and card fields; never feeding/breeding or harvest plan steps); improvement candidates are computed after the yields, a decline is refused while a candidate exists, and no candidate resolves without pausing (engine scope contract, Issue #2199).",
        "tests": [
            case("C072-normal", {"sown_grain": 2}, {"play": "C072"},
                 {"grain_delta": 2, "field_phase_run": True,
                  "improvement_action_granted": True}),
            case("C072-no-crops", {"sown_grain": 0}, {"play": "C072"},
                 {"grain_delta": 0, "field_phase_run": True,
                  "improvement_action_granted": True}),
        ],
    },
    "C073": {
        "post": "played_area",
        "effects": [
            effect("after_sow", [gain("grain", 1)],
                   cond=[cond("sow_unconditional"),
                         cond("round_in", values=[1, 2, 3, 4, 5, 6, 7, 8, 9, 10])],
                   freq="every_use", dur="permanent"),
            effect("after_sow", [gain("vegetable", 1)],
                   cond=[cond("sow_unconditional"), cond("round_number", min=11)],
                   optional=True, freq="every_use", dur="permanent", decision="owner",
                   notes="From round 11 on, 1 vegetable may be taken instead of the grain."),
        ],
        "notes": "After each unconstrained Sow action: 1 grain from the general supply; from round 11 on, 1 vegetable may be taken instead. Implemented with the dedicated AfterSowGainWithRoundAlternative variant fired from the shared after-sow dispatcher (EventKind::AfterSow); the dispatcher cannot pause for the printed grain-or-vegetable choice, so the round switch resolves deterministically (primary grain before round 11, alternate vegetable from round 11 on) and restricted sows grant nothing (src/cards/band_c.rs tests c073_gains_grain_per_unconditional_sow_before_round_11 / c073_gains_vegetable_instead_from_round_11 / c073_not_triggered_by_restricted_sow).", "implementation_status": "tested",
        "tests": [
            case("C073-normal", {"round": 5, "grain": 0}, {"sow": 1},
                 {"grain_delta": 1}),
            case("C073-round11", {"round": 12, "grain": 0},
                 {"sow": 1, "use_card": True},
                 {"vegetable_delta": 1, "grain_delta": 0}),
            case("C073-not-triggered", {"round": 5, "grain": 0},
                 {"use_space": "forest"}, {"grain_delta": 0}),
        ],
    },
    "C074": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="wood", amount=1,
                            rounds="remaining_even")]),
            effect("round_start", [gain("wood", 1)],
                   cond=[cond("round_space_has_placed_good", good="wood")],
                   freq="every_round", dur="permanent", order=1),
        ],
        "notes": "On play: place 1 wood on every unplayed even-round space; at the start of those rounds you take the wood.",
        "tests": [
            case("C074-place", {"round": 3}, {"play": "C074"},
                 {"marked_rounds": [4, 6, 8, 10, 12, 14], "placed_good": "wood"}),
            case("C074-collect", {"current_round": 4, "placed_wood": True},
                 {"start_round": 4}, {"wood_delta": 1}),
            case("C074-not-placed", {"current_round": 5, "placed_wood": False},
                 {"start_round": 5}, {"wood_delta": 0}),
        ],
    },
    "C075": {
        "post": "played_area",
        "checked_on": "2026-12-13",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "Unofficial Compendium v4.1 C075 entry: returning home phase places 1 wood on card; before building a Fireplace, Cooking Hearth, or oven, move up to 4 wood from this card to supply",
            },
            {
                "url": "https://br.boardgamearena.com/bug?id=122767",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "BGA Bug #122767 (developer titanxxh confirmed, Acerbic fixed): baking minor improvements with 'Oven' in the name (e.g., Earth Oven D059) count as ovens and trigger Firewood",
            },
            {
                "url": "https://en.boardgamearena.com/bug?id=190929",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "BGA Bug #190929 (open/unconfirmed): report that Oriental Fireplace A060 did not trigger Firewood on BGA; minor-improvement Fireplace matching remains unconfirmed",
            },
        ],
        "effects": None,
        "notes": "Core semantics clarified (2026-12-13, Compendium v4.1 + BGA Wiki + BGA Bug #122767): Cost 2 food, 0 VP, no prerequisite. Each returning home phase, place 1 wood from general supply onto this card. Before building a Fireplace, Cooking Hearth, or oven (confirmed by BGA Bug #122767 to include baking minor improvements with 'Oven' in the name such as Earth Oven D059), move up to 4 wood from this card to your supply. Open edge case: whether minor improvements with 'Fireplace' in the name (Oriental Fireplace A060, BGA Bug #190929) trigger Firewood on BGA. Remains needs_resolution due to V01/V02/V07 vocabulary/engine blockers and minor-fireplace edge case. Previous note retained: Each returning-home phase: place 1 wood on this card; before building a fireplace, cooking hearth or oven, move up to 4 wood from the card to your supply.",
        "status": "needs_resolution",
        "unresolved": [
            "effects[0]: V07 'add_to_card_storage' (placing 1 wood from general supply onto this card in each returning_home_phase) is proposal-only and not yet implemented in core vocabulary/engine",
            "effects[1].trigger: V01 'before_improvement' and V02 'improvement_matches' (Fireplace, Cooking Hearth, or oven including minor ovens per BGA Bug #122767) are proposal-only and not yet implemented",
            "effects[1].steps: V07 'take_from_card_storage' with capped partial move (up_to: 4 wood) is proposal-only and not yet implemented",
            "semantics.minor_fireplace_matching: whether minor improvements with 'Fireplace' in the name (e.g., Oriental Fireplace A060; BGA Bug #190929) trigger Firewood on BGA is unconfirmed (see docs/rule-decisions.md)",
        ],
        "tests": [
            case("C075-normal",
                 {"wood_on_card": 3, "wood_supply": 0},
                 {"before_build_improvement": "fireplace_2", "move_wood": 3},
                 {"wood_on_card": 0, "wood_supply_delta": 3},
                 notes="Before building a Fireplace, move up to 4 wood (here all 3 on card) to personal supply."),
            case("C075-capped-at-4",
                 {"wood_on_card": 6, "wood_supply": 1},
                 {"before_build_improvement": "clay_oven", "move_wood": 4},
                 {"wood_on_card": 2, "wood_supply_delta": 4},
                 notes="At most 4 wood may be moved per qualifying build; remaining wood stays on the card."),
            case("C075-minor-oven",
                 {"wood_on_card": 2, "wood_supply": 0},
                 {"before_build_improvement": "D059", "move_wood": 2},
                 {"wood_on_card": 0, "wood_supply_delta": 2},
                 notes="BGA Bug #122767 (developer confirmed & fixed): minor baking improvements with 'Oven' in the name (e.g., Earth Oven D059) trigger Firewood."),
            case("C075-timing-pending", {}, {"play": "C075"},
                 {"review_status": "needs_resolution"},
                 notes="Fail-closed: V07 card storage, V01 before_improvement, V02 improvement_matches, and minor-fireplace matching (#190929) are not yet resolved/implemented."),
        ],
    },
    "C076": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [gain("wood", 2)],
                   cond=[cond("worker_space_used",
                              spaces=["forest", "copse", "grove"])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each use of a wood accumulation space (Forest, Copse or Grove) grants 2 extra wood. Cost 3 wood; prerequisite 3 occupations played. Engine definition: src/cards/band_c.rs verified_band_c_cards().",
        "implementation_status": "tested",
        "tests": [
            case("C076-normal", {"wood_available": 3}, {"use_space": "forest"},
                 {"wood_delta": 2}),
            case("C076-copse", {"wood_available": 3}, {"use_space": "copse"},
                 {"wood_delta": 2}),
            case("C076-not-triggered", {"wood_available": 3},
                 {"use_space": "clay_pit"}, {"wood_delta": 0}),
        ],
    },
    "C077": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="clay", amount=1,
                            rounds=3)]),
            effect("round_start", [gain("clay", 1)],
                   cond=[cond("round_space_has_placed_good", good="clay")],
                   freq="every_round", dur="permanent", order=1),
        ],
        "notes": "On play: place 1 clay on each of the next 3 round spaces; at the start of those rounds you take the clay.",
        "tests": [
            case("C077-place", {"round": 5}, {"play": "C077"},
                 {"marked_rounds": [6, 7, 8], "placed_good": "clay"}),
            case("C077-collect", {"current_round": 7, "placed_clay": True},
                 {"start_round": 7}, {"clay_delta": 1}),
            case("C077-not-placed", {"current_round": 9, "placed_clay": False},
                 {"start_round": 9}, {"clay_delta": 0}),
        ],
    },
    "C078": {
        "implementation_status": "tested",
        "post": "played_area",
        "checked_on": "2026-12-11",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="reed", amount=1,
                            schedule={"mode": "offsets", "offsets": [5, 7, 9, 11, 13],
                                      "overflow": "discard"})],
                   notes="Place 1 reed on each round space current+5/7/9/11/13; rounds past 14 are discarded."),
            effect("round_start", [gain("reed", 1)],
                   cond=[cond("round_space_has_placed_good", good="reed")],
                   freq="every_round", dur="permanent", order=1,
                   notes="At the start of each marked round take the reed this card placed."),
        ],
        "notes": "On play: place 1 reed on the round spaces 5, 7, 9, 11 and 13 rounds ahead of the current round (rounds past 14 discarded); at the start of those rounds you take the reed.",
        "tests": [
            case("C078-normal", {"current_round": 1, "food": 1}, {"play": "C078"},
                 {"food_delta": -1,
                  "reed_on_round_spaces": {"6": 1, "8": 1, "10": 1, "12": 1, "14": 1}},
                 notes="Played in round 1 with the 1-food cost paid: reed is placed on rounds 6/8/10/12/14 (current+5/7/9/11/13)."),
            case("C078-round-start", {"current_round": 6, "placed_reed": True},
                 {"start_round": 6}, {"reed_delta": 1},
                 notes="At the start of a marked round the reed this card placed there is collected."),
            case("C078-overflow", {"current_round": 6, "food": 1}, {"play": "C078"},
                 {"food_delta": -1, "reed_on_round_spaces": {"11": 1, "13": 1}},
                 notes="Played in round 6: current+5=11 and current+7=13 are placed; current+9/11/13 would exceed round 14 and are discarded."),
        ],
    },
    "C079": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="stone", amount=1,
                            rounds="remaining_even")]),
            effect("round_start", [gain("stone", 1)],
                   cond=[cond("round_space_has_placed_good", good="stone")],
                   freq="every_round", dur="permanent", order=1),
        ],
        "notes": "On play: place 1 stone on every unplayed even-round space; at the start of those rounds you take the stone.",
        "tests": [
            case("C079-place", {"round": 3}, {"play": "C079"},
                 {"marked_rounds": [4, 6, 8, 10, 12, 14], "placed_good": "stone"}),
            case("C079-collect", {"current_round": 4, "placed_stone": True},
                 {"start_round": 4}, {"stone_delta": 1}),
            case("C079-not-placed", {"current_round": 5, "placed_stone": False},
                 {"start_round": 5}, {"stone_delta": 0}),
        ],
    },
    "C080": {
        "post": "played_area",
        "effects": [
            effect("after_field_gained",
                   [exchange(give=[{"good": "food", "amount": 1}],
                             receive=[{"good": "stone", "amount": 1}])],
                   optional=True, freq="every_use", dur="permanent",
                   decision="owner"),
        ],
        "notes": "Whenever a field tile or card field is gained and plowed, you may buy 1 stone for 1 food.",
        "tests": [
            case("C080-normal", {"fields_gained": 1, "food": 1},
                 {"plow_field": 1, "buy_stone": True},
                 {"stone_delta": 1, "food_delta": -1}),
            case("C080-declined", {"fields_gained": 1, "food": 1},
                 {"plow_field": 1, "buy_stone": False},
                 {"stone_delta": 0, "food_delta": 0}),
            case("C080-no-food", {"fields_gained": 1, "food": 0},
                 {"plow_field": 1, "buy_stone": True},
                 {"stone_delta": 0, "food_delta": 0}),
        ],
    },
    "C081": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("on_play",
                   [{"operation": "other", "target": "owner",
                     "params": {"description": (
                         "Place 2 material markers of each kind (wood, clay, reed, stone) on "
                         "this card. Thereafter, whenever any player (including you) takes "
                         "5+ wood, 4+ clay, 3+ reed or 3+ stone in one worker action, take "
                         "1 marker of the matching kind from this card (none once that kind "
                         "is exhausted).")}}],
                   freq="once_per_play", dur="permanent",
                   notes="Engine vocabulary: CardStackLoadMultiset (unordered on-card multiset "
                         "in PublicState::card_stacks, created by the play executor) + "
                         "AfterAnyTakeGainFromCardStack thresholds wood 5 / clay 4 / reed 3 / "
                         "stone 3, resolved by the dedicated after-worker scan "
                         "dispatch_after_any_take_card_stacks; prerequisite resource_at_least "
                         "reed 1 + stone 1 (all-of) as CardRequirement::ResourceAtLeast."),
        ],
        "notes": "Cost: 1 wood + 1 clay. Prerequisite: stock has 1+ reed and 1+ stone (all-of). "
                 "On play: place 2 material markers of each kind on this card; whenever any "
                 "player (including you) takes 5+ wood, 4+ clay, 3+ reed or 3+ stone in one "
                 "worker action, take 1 marker of the matching kind from this card (limited to "
                 "the 2 markers per kind; an exhausted kind grants nothing).",
        "status": "bga_checked",
        "tests": [
            case("C081-normal", {"wood": 2, "clay": 2, "reed": 1, "stone": 1},
                 {"play": "C081"},
                 {"markers": {"wood": 2, "clay": 2, "reed": 2, "stone": 2}},
                 notes="Play through the MajorImprovement space; cost wood 1 + clay 1 paid."),
            case("C081-trigger-wood", {"card_played": True, "markers_wood": 2},
                 {"other_player_takes": {"good": "wood", "amount": 6}},
                 {"owner_wood_delta": 1, "markers_wood": 1}),
            case("C081-threshold-not-met", {"card_played": True, "markers_wood": 2},
                 {"other_player_takes": {"good": "wood", "amount": 4}},
                 {"owner_wood_delta": 0, "markers_wood": 2}),
            case("C081-owner-take", {"card_played": True, "markers_wood": 2},
                 {"owner_takes": {"good": "wood", "amount": 5}},
                 {"owner_wood_delta": 6, "markers_wood": 1},
                 notes="The owner's own take counts (あなたを含む): 5 taken + 1 granted."),
            case("C081-exhausted", {"card_played": True, "markers_wood": 0,
                                    "markers_clay": 2, "markers_reed": 2, "markers_stone": 2},
                 {"other_player_takes": {"good": "wood", "amount": 6}},
                 {"owner_wood_delta": 0},
                 notes="Only 2 markers per kind exist; an exhausted kind grants nothing."),
            case("C081-prerequisite-not-met", {"wood": 2, "clay": 2, "reed": 0, "stone": 1},
                 {"play": "C081"},
                 {"play_rejected": True},
                 notes="resource_at_least reed 1 (and stone 1) is all-of."),
        ],
    },
    "C082": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [spend("food", 2), gain("wood", 1), gain("clay", 1),
                    gain("reed", 1), gain("stone", 1)],
                   cond=[cond("worker_space_used", space="day_laborer")],
                   optional=True, freq="every_use", dur="permanent",
                   decision="owner"),
        ],
        "notes": "After using the Day Laborer space: may pay 2 food to buy 1 wood, 1 clay, 1 reed and 1 stone.",
        "tests": [
            case("C082-normal", {"food": 2},
                 {"use_space": "day_laborer", "buy": True},
                 {"food_delta": -2, "wood_delta": 1, "clay_delta": 1,
                  "reed_delta": 1, "stone_delta": 1}),
            case("C082-not-enough", {"food": 1},
                 {"use_space": "day_laborer", "buy": True},
                 {"food_delta": 0, "wood_delta": 0, "clay_delta": 0,
                  "reed_delta": 0, "stone_delta": 0}),
            case("C082-declined", {"food": 5},
                 {"use_space": "day_laborer", "buy": False},
                 {"food_delta": 0, "wood_delta": 0}),
            case("C082-other-space", {"food": 2},
                 {"use_space": "forest", "buy": True},
                 {"food_delta": 0, "wood_delta": 0}),
        ],
    },
    "C084": {
        "post": "played_area",
        "effects": [
            effect("returning_home_phase",
                   [spend("grain", 1),
                    special("breed_animal", animal_types=1)],
                   cond=[cond("round_has_no_harvest")],
                   optional=True, freq="every_round", dur="permanent",
                   snap="after_event", order=0, decision="owner",
                   notes="At the end of each round without a harvest (R1,2,3,5,6,8,10,12), the owner may pay 1 grain to breed exactly one animal type. Not a breeding phase. The grain must come from the supply (A084 may additionally pay with grain standing in the fields; C084 may not). Eligibility mirrors the normal breeding conditions: at least 2 animals of the type and room for one more (same-species pasture with free capacity, an empty pasture with capacity, a free stable, or a free pet slot). One species is bred per use. The engine resolves the printed 'may' greedily (breeds when able) because the round-end dispatch site cannot carry a player decision; species are chosen in sheep -> boar -> cattle order. This differs from A084 only in the field-grain option. Resolution semantics fixed by parent card t_e19fcf17 (shared A084/C084/D167 helper); not a breeding phase, so no breeding-phase triggers fire."),
        ],
        "notes": "At the end of each harvest-less round: pay 1 grain (from the supply only) to breed exactly 1 animal type (same-species >= 2 plus free capacity). Not a breeding phase. Effects were previously needs_resolution; resolved per parent card t_e19fcf17 (shared A084/C084/D167 special-breed helper) and implemented with tests.",
        "implementation_status": "tested",
        "tests": [
            case("C084-normal",
                 {"card_played": True, "owner_grain": 1,
                  "animals": {"sheep": 2},
                  "round_ends_with": "no_harvest"},
                 {"at_returning_home": {"breed": "sheep", "pay_from": "supply"}},
                 {"owner_grain_delta": -1, "sheep_delta": 1}),
            case("C084-not-triggered",
                 {"card_played": True, "owner_grain": 1,
                  "animals": {"sheep": 2},
                  "round_ends_with": "harvest"},
                 {"at_returning_home": {"breed": "sheep"}},
                 {"owner_grain_delta": 0, "sheep_delta": 0},
                 notes="Harvest rounds never trigger the card; normal harvest breeding is unaffected."),
            case("C084-no-grain",
                 {"card_played": True, "owner_grain": 0,
                  "animals": {"sheep": 2},
                  "round_ends_with": "no_harvest"},
                 {"at_returning_home": {"breed": None}},
                 {"breeding_occurs": False}),
            case("C084-field-grain-not-allowed",
                 {"card_played": True, "owner_grain": 0,
                  "fields": [{"crop": "grain", "amount": 1}],
                  "animals": {"sheep": 2},
                  "round_ends_with": "no_harvest"},
                 {"at_returning_home": {"breed": None, "pay_from": "field"}},
                 {"breeding_occurs": False, "field_grain_delta": 0},
                 notes="Unlike A084, C084 cannot pay with grain standing in the fields."),
            case("C084-capacity-full-picks-other",
                 {"card_played": True, "owner_grain": 1,
                  "animals": {"sheep": 2, "cattle": 2},
                  "sheep_pasture_capacity": 2,
                  "pet_slot": "occupied",
                  "round_ends_with": "no_harvest"},
                 {"at_returning_home": {"breed": "cattle", "pay_from": "supply"}},
                 {"owner_grain_delta": -1, "sheep_delta": 0, "cattle_delta": 1},
                 notes="Sheep are full; the single eligible type is cattle, so the one offspring is cattle."),
            case("C084-no-capacity",
                 {"card_played": True, "owner_grain": 1,
                  "animals": {"sheep": 2},
                  "sheep_pasture_capacity": 2,
                  "no_stables": True,
                  "no_pet_slot": True,
                  "round_ends_with": "no_harvest"},
                 {"at_returning_home": {"breed": None}},
                 {"breeding_occurs": False, "owner_grain_delta": 0}),
        ],
    },
    "C085": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [spend("grain", 1), spend("food", 2),
                    capacity(scope="card", person_capacity=1)],
                   cond=[cond("house_is", house=["clay", "stone"])],
                   optional=True, freq="once_per_play", dur="permanent",
                   snap="live_state", decision="owner"),
        ],
        "notes": "While living in a clay or stone house: on play you may pay 1 grain and 2 food to make this card housing for exactly 1 person.",
        "tests": [
            case("C085-clay", {"house": "clay", "grain": 1, "food": 2},
                 {"play": "C085", "pay": True},
                 {"grain_delta": -1, "food_delta": -2,
                  "card_person_capacity": 1}),
            case("C085-stone", {"house": "stone", "grain": 1, "food": 2},
                 {"play": "C085", "pay": True},
                 {"grain_delta": -1, "food_delta": -2,
                  "card_person_capacity": 1}),
            case("C085-wood-house", {"house": "wood", "grain": 1, "food": 2},
                 {"play": "C085", "pay": True},
                 {"card_person_capacity": 0, "grain_delta": 0}),
            case("C085-declined", {"house": "clay", "grain": 1, "food": 2},
                 {"play": "C085", "pay": False},
                 {"card_person_capacity": 0, "grain_delta": 0}),
        ],
    },
    "C087": {
        "post": "played_area",
        "effects": [
            {
                "trigger": "anytime",
                "conditions": [
                    {"predicate": "has_stone_house", "params": {}},
                    {"predicate": "room_count", "params": {"min": 4}},
                ],
                "steps": [
                    {
                        "operation": "build_room",
                        "target": "owner",
                        "params": {
                            "amount": 1,
                            "free": True,
                            "counts_as_build_rooms_action": False,
                            "source": "stone_room_on_card",
                        },
                    }
                ],
                "optional": True,
                "frequency": "once_per_game",
                "duration": "permanent",
                "snapshot": "live_state",
                "order": 0,
                "decision_owner": "owner",
                "notes": "On play the owner places 1 stone room on this card. While the owner has a stone house with at least 4 rooms, once per game at any time they may build that stored stone room for free on an orthogonally adjacent unused farmyard space.",
            }
        ],
        "checked_on": "2026-12-13",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "Unofficial Compendium v4.1 (p.33, C087 Mason): confirms stone room on card and free anytime placement once owner has a stone house with at least 4 rooms",
            },
            {
                "url": "https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "Lookout 2016 Official Rules (pp.7-8): standard room placement requires an unused farmyard space orthogonally adjacent to an existing room",
            },
            {
                "url": "https://br.boardgamearena.com/bug?id=111642",
                "language": "en",
                "checked_on": "2026-12-13",
                "note": "BGA bug #111642 (marked not a bug by developer): confirms both stone house and at least 4 rooms are required before placing the stored stone room",
            },
        ],
        "notes": "Rule semantics resolved via Compendium v4.1, Lookout Official Rules (pp.7-8), BGA wiki (?p=3002), and BGA bug #111642: on play, place 1 stone room on this card; once the owner lives in a stone house with 4 or more rooms, they may add that stone room at any time (once per game, optional) to an orthogonally adjacent unused farmyard space without paying building resources. Implemented in src/cards/per_card/c087.rs as CardEffect::Anytime with AnytimeActionKind::BuildRoomWithoutPerson { minimum_rooms: 4, stone_only: true } (OncePerGame, hard commit, own-turn before/after work windows), reusing the shared anytime foundation; tests cover C087-normal, C087-under-4-rooms-blocked and C087-once-only. The any-time window beyond the owner's own turn remains the shared V10 boundary tracked like D087.",
        "status": "bga_checked",
        "unresolved": [],
        "tests": [
            case("C087-normal", {"stone_room_on_card": 1, "house": "stone", "rooms": 4, "adjacent_unused_space": True, "stone": 0, "reed": 0, "occupation_in_play": ["C087"]}, {"use_card_anytime": "C087"}, {"rooms_delta": 1, "stone_room_on_card": 0, "stone_delta": 0, "reed_delta": 0}, "effect_only", "With a stone house of at least 4 rooms and an orthogonally adjacent unused farmyard space, the owner can add the stored stone room at any time without paying building resources."),
            case("C087-under-4-rooms-blocked", {"stone_room_on_card": 1, "house": "stone", "rooms": 3, "adjacent_unused_space": True, "occupation_in_play": ["C087"]}, {"use_card_anytime": "C087"}, {"legal": False}, "legal_play", "Having a stone house with fewer than 4 rooms (or a non-stone house with 4+ rooms) does not unlock adding the stored stone room."),
            case("C087-once-only", {"stone_room_on_card": 0, "house": "stone", "rooms": 5, "adjacent_unused_space": True, "occupation_in_play": ["C087"]}, {"use_card_anytime": "C087"}, {"legal": False}, "legal_play", "Only 1 stone room is placed on the card on play; once built, the card cannot be activated again."),
        ],
    },
    "D002": {
        "post": "left_neighbor_hand",
        "implementation_status": "implemented",
        "effects": [effect("on_play", [action("renovation")], optional=True, decision="owner")],
        "notes": "May immediately take a normal-cost Renovation action, then pass left.",
        "tests": [
            case("D002-normal", {"house": "wood", "food": 2, "clay": 2, "reed": 1},
                 {"play": "D002", "renovate": True},
                 {"house": "clay", "renovation_granted": True, "food_delta": -1,
                  "clay_delta": -2, "reed_delta": -1, "post_play": "left_neighbor_hand"}),
            case("D002-declined", {"house": "wood", "food": 2, "clay": 2, "reed": 1},
                 {"play": "D002", "renovate": False},
                 {"house": "wood", "renovation_granted": True, "food_delta": -1,
                  "clay_delta": 0, "reed_delta": 0, "post_play": "left_neighbor_hand"}),
            case("D002-unaffordable", {"house": "wood", "food": 2, "clay": 0, "reed": 0},
                 {"play": "D002"},
                 {"house": "wood", "renovation_granted": False, "food_delta": -1,
                  "post_play": "left_neighbor_hand"}),
        ],
    },
    "D003": {
        "post": "left_neighbor_hand",
        "implementation_status": "implemented",
        "effects": [effect("on_play", [action("sow", fields=1)], optional=True, decision="owner")],
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/D003.jpg",
                "language": "ja",
                "checked_on": "2026-12-15",
                "note": "Card face: the owner can (need not) sow in exactly one field.",
            },
            {
                "url": "https://www.lookout-spiele.de/upload/de_agricolare_artifex.html_DECK_rules_DE_EN_web_2.pdf",
                "language": "en",
                "checked_on": "2026-12-15",
                "note": "Publisher clarification: field-count-limited sowing is not unconditional.",
            },
        ],
        "notes": "May immediately sow in exactly one field with the usual crop cost and yield, then pass left. The field limit is not an unconditional Sow. Unspecified headless choice declines.",
        "tests": [
            case("D003-normal", {"empty_fields": 2, "grain": 1},
                 {"play": "D003", "sow": 1, "field": 1, "crop": "grain"},
                 {"sown_fields": 1, "grain_delta": -1, "field": 1, "crop_stack": 3,
                  "post_play": "left_neighbor_hand"}),
            case("D003-no-field", {"empty_fields": 0, "grain": 1}, {"play": "D003"},
                 {"sown_fields": 0, "grain_delta": 0, "choice_offered": False,
                  "post_play": "left_neighbor_hand"}),
            case("D003-declined", {"empty_fields": 1, "grain": 1},
                 {"play": "D003", "decline": True},
                 {"sown_fields": 0, "grain_delta": 0, "post_play": "left_neighbor_hand"}),
            case("D003-save-replay", {"empty_fields": 2, "vegetable": 1},
                 {"play": "D003", "restore_pending": True, "sow": 1, "field": 0, "crop": "vegetable"},
                 {"sown_fields": 1, "field": 0, "vegetable_delta": -1, "crop_stack": 2,
                  "replay_matches": True, "post_play": "left_neighbor_hand"}),
            case("D003-conditional-sow", {"empty_fields": 1, "grain": 1, "stables": 1, "played": ["B054"]},
                 {"play": "D003", "sow": 1, "field": 0, "crop": "grain"},
                 {"sown_fields": 1, "unconditional": False, "food_delta": 0,
                  "post_play": "left_neighbor_hand"}),
        ],
    },
    "D004": {
        "implementation_status": "implemented",
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [gain("wood", per(count("stone_in_supply"), 1))])],
        "notes": "Gain 1 wood per stone in supply; pass left.",
        "tests": [
            case("D004-normal", {"stone": 3, "occupations": 3}, {"play": "D004"}, {"wood_delta": 3}),
            case("D004-zero", {"stone": 0, "occupations": 3}, {"play": "D004"}, {"wood_delta": 0}),
        ],
    },
    "D005": {
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [gain("clay", per(count("sown_field"), 1))])],
        "notes": "Requires at least 1 cultivated field; gain 1 clay per cultivated field. The current card definition uses pass_left, retaining the printed destination. Dedicated tests/e2e/d005-field-clay.test.cjs exercises real normally dealt D005, three legal plowed fields, two actual planted fields, atomic prerequisite rejection before sowing, the rendered minor-play UI, exact clay/food settlement and left transfer with canonical browser save/replay.",
        "implementation_status": "tested",
        "tests": [
            case("D005-normal", {"sown_fields": 2}, {"play": "D005"}, {"clay_delta": 2}),
            case("D005-prerequisite", {"sown_fields": 0}, {"play": "D005"},
                 {"play_rejected": True, "clay_delta": 0, "food_delta": 0}),
        ],
    },
    "D006": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [choice(options=[{"kind": "exchange",
                                     "give": [{"good": "wood", "amount": n}],
                                     "receive": [{"good": "stone", "amount": n}]}
                                    for n in (0, 1, 2, 3)])],
                   optional=True, decision="owner"),
        ],
        "notes": "Exchange up to 3 wood for 1 stone each; pass left.",
        "tests": [
            case("D006-normal", {"wood": 3}, {"play": "D006", "choose": 2},
                 {"wood_delta": -2, "stone_delta": 2}),
            case("D006-zero", {"wood": 0}, {"play": "D006", "choose": 0},
                 {"wood_delta": 0, "stone_delta": 0}),
        ],
    },
    "D007": {
        "implementation_status": "implemented",
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [gain("food", table("round", {"3": 3, "6": 4, "9": 5, "12": 6}))],
                   cond=[cond("round_in", values=[3, 6, 9, 12])]),
        ],
        "notes": "Playing in round 3/6/9/12 gives 3/4/5/6 food; pass left.",
        "tests": [
            case("D007-normal", {"round": 3}, {"play": "D007"}, {"food_delta": 3}),
            case("D007-round12", {"round": 12}, {"play": "D007"}, {"food_delta": 6}),
            case("D007-not-triggered", {"round": 4}, {"play": "D007"}, {"food_delta": 0}),
        ],
    },
    "D010": {
        "post": "played_area",
        "effects": [
            effect("round_end",
                   [spend("food", 1), action("family_growth")],
                   cond=[cond("rooms_exceed_people")],
                   optional=True, freq="once_per_round", dur="permanent",
                   decision="owner"),
        ],
        "notes": "Returning-home phase: with more rooms than people, pay 1 food for a Family Growth action.",
        "tests": [
            case("D010-normal", {"rooms": 3, "people": 2, "food": 1},
                 {"use_card": True},
                 {"food_delta": -1, "family_growth_granted": True}),
            case("D010-not-triggered", {"rooms": 2, "people": 2, "food": 1},
                 {"use_card": True}, {"food_delta": 0, "family_growth_granted": False}),
        ],
    },
    "D011": {
        "post": "played_area",
        "effects": [
            effect("passive", [capacity(scope="pasture_size_1", animal_capacity=3)],
                   freq="always", dur="permanent", snap="live_state"),
            effect("passive", [capacity(scope="pasture_size_1_with_stable", animal_capacity=6)],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "A 1-space pasture holds 3 animals (6 with a stable). Pasture/stable "
                 "capacity modifier implemented through the common PassiveRule set "
                 "in src/cards.rs; capacity is recomputed from live state.",
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("D011-normal", {"pasture_size": 1, "stables": 0}, {"play": "D011"},
                 {"animal_capacity": 3}),
            case("D011-stable", {"pasture_size": 1, "stables": 1}, {"play": "D011"},
                 {"animal_capacity": 6}),
            case("D011-two-space-pasture-unaffected",
                 {"pasture_size": 2, "stables": 0}, {"play": "D011"},
                 {"animal_capacity": 4},
                 notes="A two-space pasture keeps the base 2-per-space rule (4); "
                       "only 1-space pastures are changed."),
        ],
    },
    "D012": {
            "post": "played_area",
            "effects": [
                effect("harvest_feeding", [gain("food", 1)],
                       freq="every_harvest", dur="permanent"),
                effect("passive", [special("forbid_house_animals")],
                       freq="always", dur="permanent", snap="live_state", order=1),
            ],
            "notes": "Gain 1 food in each feeding phase. The printed 'no animals in the house' restriction is not implemented (the engine has no house-animal state); tracked as follow-up work.",
            "implementation_status": "in_progress",
            "tests": [
            case("D012-normal", {"food": 0}, {"run_harvest": True}, {"food_delta": 1}),
            case("D012-house-animals", {"house_animal_slots": 1}, {"play": "D012"},
                 {"house_animal_slots": 0}),
        ],
    },
    "D016": {
        "post": "played_area",
        "effects": [
            effect("before_worker_space", [stable(1, wood_cost=1)],
                   cond=[cond("worker_space_used", space="sheep_market")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
            effect("before_worker_space", [stable(1, wood_cost=0)],
                   cond=[cond("worker_space_used", space="cattle_market")],
                   optional=True, freq="every_use", dur="permanent", order=1,
                   decision="owner"),
        ],
        "notes": ("Before Sheep Market build 1 stable for 1 wood; before Cattle Market "
                  "build it free. Defined in src/cards/per_card/D016.rs (Issue #3018): cost "
                  "wood 1 + food 1, 0 points, minor improvement; the two market branches "
                  "ride PassiveRule::ActionTiming carrying "
                  "ActionTimingRule::d016_wooden_whey_bucket_sheep / "
                  "::d016_wooden_whey_bucket_cattle (BeforeWorkerSpace + "
                  "OptionalBuildStable, optional). The definition reaches the default "
                  "registry through the build.rs-collected per-card chain in "
                  "verified_band_a_cards. Live dispatch presents the optional stable offer "
                  "via build_stable_before_space_offer and resolves it through "
                  "PendingResolution::BuildStable; D016 is dealt in the 2-4 player pool. "
                  "Unit tests in "
                  "the per-card file cover D016-sheep / D016-cattle / D016-not-triggered "
                  "through ActionTimingScenario."),
        "implementation_status": "tested",
        "tests": [
            case("D016-sheep", {"wood": 1, "stables": 0}, {"use_space": "sheep_market"},
                 {"stables_delta": 1, "wood_delta": -1}),
            case("D016-cattle", {"wood": 0, "stables": 0}, {"use_space": "cattle_market"},
                 {"stables_delta": 1, "wood_delta": 0}),
            case("D016-not-triggered", {"wood": 1, "stables": 0}, {"use_space": "forest"},
                 {"stables_delta": 0}),
        ],
    },
    "D017": {
        "post": "played_area",
        "effects": [
            effect("before_sow", [spend("food", 3), plow(1)],
                   cond=[cond("sow_unconditional")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Before each unconditional Sow, may pay 3 food to plow 1 field.",
        "tests": [
            case("D017-normal", {"food": 3, "fields": 2}, {"sow": 1, "use_card": True},
                 {"food_delta": -3, "fields_delta": 1}),
            case("D017-declined", {"food": 3, "fields": 2}, {"sow": 1, "use_card": False},
                 {"food_delta": 0, "fields_delta": 0}),
        ],
    },
    "D019": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [spend("clay", 1, return_to="accumulation_space"), plow(1)],
                   cond=[cond("worker_space_used", spaces=["clay_pit"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After a clay accumulation space, may pay 1 clay to plow 1 field and return the clay there.",
        "tests": [
            case("D019-normal", {"clay": 2, "fields": 2},
                 {"use_space": "clay_pit", "use_card": True},
                 {"clay_delta": -1, "fields_delta": 1, "space_clay_delta": 1}),
            case("D019-not-triggered", {"clay": 2, "fields": 2},
                 {"use_space": "forest", "use_card": True}, {"fields_delta": 0}),
        ],
    },
    "D021": {
        "post": "played_area",
        "effects": [
            effect("after_improvement_declined", [action("family_growth")],
                   cond=[cond("declined_improvement", kind="minor"),
                         cond("has_empty_room")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Declining a Minor Improvement action while a room is free: may take Family Growth instead.",
        "tests": [
            case("D021-normal", {"empty_rooms": 1}, {"decline_improvement": "minor"},
                 {"family_growth_granted": True}),
            case("D021-not-triggered", {"empty_rooms": 0}, {"decline_improvement": "minor"},
                 {"family_growth_granted": False}),
        ],
    },
    "D026": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("allow_major_via_minor",
                                       improvements=["joinery", "well"])],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "Joinery and Well may be built with a Minor Improvement action (PassiveRule::AllowMajorViaMinor). Both may also be built together with one Major Improvement action: Detail::BuyPair builds the pair on Space::MajorImprovement for the sum of both printed costs, with each build running the normal improvement hooks. Covered by tests/d026_e024_major_via_minor.rs.",
 "implementation_status": "in_progress",
        "tests": [
            case("D026-normal", {"hand": ["joinery"]}, {"use_space": "minor_improvement"},
                 {"can_build": ["joinery", "well"]}),
            case("D026-other-major", {"hand": ["clay_oven"]}, {"use_space": "minor_improvement"},
                 {"can_build": []}),
        ],
    },
    "D028": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [spend("food", 2), action("play_occupation")],
                   cond=[cond("worker_space_used", space="lessons")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After Lessons: pay 2 food to play 1 additional occupation.",
        "tests": [
            case("D028-normal", {"food": 2, "hand_occupations": 2}, {"use_space": "lessons"},
                 {"food_delta": -2, "extra_occupation_granted": True}),
            case("D028-declined", {"food": 2, "hand_occupations": 2},
                 {"use_space": "lessons", "use_card": False}, {"food_delta": 0}),
        ],
    },
    "D032": {
        "post": "played_area",
        "effects": [
            effect("end_scoring", [points(2)],
                   cond=[cond("goods_in_fields_before_final_harvest_at_least", n=7)],
                   freq="end_of_game", dur="permanent", snap="live_state"),
        ],
        "notes": "At scoring, 2 bonus points if at least 7 goods stood in the fields before the final harvest.",
 "implementation_status": "implemented",
        "tests": [
            case("D032-normal", {"goods_in_fields_before_final_harvest": 7},
                 {"end_scoring": True}, {"points_delta": 2}),
            case("D032-boundary", {"goods_in_fields_before_final_harvest": 6},
                 {"end_scoring": True}, {"points_delta": 0}),
        ],
    },
    "D034": {
        "post": "played_area",
        "effects": [
            effect("end_scoring", [points(4)],
                   cond=[cond("stone_rooms_exceed_people")],
                   freq="end_of_game", dur="permanent", snap="live_state"),
        ],
        "notes": "At scoring, 4 bonus points if stone rooms outnumber people; only one card may award this.",
 "implementation_status": "implemented",
        "tests": [
            case("D034-normal", {"stone_rooms": 3, "people": 2}, {"end_scoring": True},
                 {"points_delta": 4}),
            case("D034-boundary", {"stone_rooms": 2, "people": 2}, {"end_scoring": True},
                 {"points_delta": 0}),
        ],
    },
    "D038": {
        "post": "played_area",
        "effects": [
            effect("harvest_field_phase",
                   [gain("food", table("cattle", {"1": 1, "3": 2, "5": 3}))],
                   freq="every_harvest", dur="permanent"),
            effect("end_scoring", [points(per(count("cattle"), 0.5))],
                   freq="end_of_game", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Each harvest: 1/2/3 food for at least 1/3/5 cattle. At scoring: 1 point per 2 cattle.",
        "implementation_status": "tested",
        "tests": [
            case("D038-normal", {"cattle": 3}, {"run_harvest": True}, {"food_delta": 2}),
            case("D038-zero", {"cattle": 0}, {"run_harvest": True}, {"food_delta": 0}),
            case("D038-scoring", {"cattle": 5}, {"end_scoring": True}, {"points_delta": 2}),
        ],
    },
    "D040": {
        "post": "played_area",
        "effects": [
            effect(
                "on_play",
                [special(
                    "place_on_round_spaces",
                    schedule={
                        "mode": "alternating_remaining",
                        "sequence": [
                            {"good": "clay", "amount": 1},
                            {"good": "boar", "amount": 1},
                        ],
                        "overflow": "discard",
                    },
                )],
            ),
        ],
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-03",
                "note": "Agricola (Revised Edition) Unofficial Compendium v4.1; English card text and rulings",
            }
        ],
        "checked_on": "2026-12-14",
        "implementation_status": "tested",
        "notes": "On play, place 1 clay and 1 wild boar alternately on all remaining round spaces starting with clay; collect each at its round start. Stays in played_area (Issue #715).",
        "tests": [
            case("D040-cost-prereq", {"fields": 2, "occupations": 1}, {"play": "D040"},
                 {"can_play": True}, scope="legal_play"),
            case("D040-prereq-fail", {"fields": 1, "occupations": 1}, {"play": "D040"},
                 {"can_play": False, "error": "prerequisite_not_met"}, scope="legal_play"),
            case("D040-normal", {"round": 10}, {"play": "D040"},
                 {"marked_rounds": [11, 12, 13, 14],
                  "goods_per_space": [{"clay": 1}, {"boar": 1}, {"clay": 1}, {"boar": 1}]}),
            case("D040-last-round", {"round": 14}, {"play": "D040"},
                 {"marked_rounds": []}),
        ],
    },
    "D041": {
        "post": "played_area",
        "effects": [
            effect(
                "on_play",
                [special(
                    "place_on_round_spaces",
                    schedule={
                        "mode": "alternating_remaining",
                        "sequence": [
                            {"good": "food", "amount": 1},
                            {"good": "sheep", "amount": 1},
                        ],
                        "overflow": "discard",
                    },
                )],
            ),
        ],
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-03",
                "note": "Agricola (Revised Edition) Unofficial Compendium v4.1; English card text and rulings",
            }
        ],
        "checked_on": "2026-12-14",
        "implementation_status": "tested",
        "notes": "On play, place 1 food and 1 sheep alternately on all remaining round spaces starting with food; collect each at its round start. Stays in played_area (Issue #715).",
        "tests": [
            case("D041-cost-prereq", {"occupations": 3, "wood": 2}, {"play": "D041"},
                 {"can_play": True}, scope="legal_play"),
            case("D041-prereq-fail", {"occupations": 2, "wood": 2}, {"play": "D041"},
                 {"can_play": False, "error": "prerequisite_not_met"}, scope="legal_play"),
            case("D041-normal", {"round": 10}, {"play": "D041"},
                 {"marked_rounds": [11, 12, 13, 14],
                  "goods_per_space": [{"food": 1}, {"sheep": 1}, {"food": 1}, {"sheep": 1}]}),
            case("D041-last-round", {"round": 14}, {"play": "D041"},
                 {"marked_rounds": []}),
        ],
    },
    "D043": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amounts=[0, 1, 2, 3])]),
        ],
        "notes": "Place 0, 1, 2 and 3 food on the next 4 round spaces in that order.",
        "implementation_status": "in_progress",
        "tests": [
            case("D043-normal", {"round": 4}, {"play": "D043"},
                 {"round_space_food": [0, 1, 2, 3]}),
            case("D043-late", {"round": 12}, {"play": "D043"},
                 {"round_space_food": [0, 1]}),
        ],
    },
    "D047": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=2, rounds="remaining")]),
        ],
        "notes": "Place 2 food on each remaining round space.",
        "tests": [
            case("D047-normal", {"round": 10}, {"play": "D047"},
                 {"rounds_with_food": 5, "food_per_space": 2}),
            case("D047-last-round", {"round": 14}, {"play": "D047"},
                 {"rounds_with_food": 1}),
        ],
    },
    "D052": {
        "post": "played_area",
        "implementation_status": "tested",
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/D052.jpg",
                "language": "ja",
                "checked_on": "2026-12-19",
                "note": "Printed card image: verifies the occupation prerequisite and returning-home timing.",
            },
        ],
        "effects": [
            effect("returning_home_phase", [gain("food", 1)],
                   cond=[cond("resource_greater_than", good="clay", than="wood")],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "Printed D052: 1 wood and 1 occupation; each returning-home phase before harvest, gain 1 food if clay in supply exceeds wood.",
        "tests": [
            case("D052-prerequisite", {"occupations": 0, "wood": 1}, {"play": "D052"},
                 {"can_play": False, "error": "prerequisite_not_met"}, scope="legal_play"),
            case("D052-feed-same-harvest", {"round": 4, "clay": 3, "wood": 2, "food": 3},
                 {"final_worker": True, "run_harvest": True},
                 {"preview_food": 4, "food_after_feeding": 0, "begging_cards": 0}),
            case("D052-normal", {"clay": 3, "wood": 2}, {"run_round": True},
                 {"food_delta": 1}),
            case("D052-not-triggered", {"clay": 2, "wood": 2}, {"run_round": True},
                 {"food_delta": 0}),
        ],
    },
    "D054": {
        "post": "played_area",
        "effects": [
            effect("work_phase_start", [gain("food", 1)],
                   cond=[cond("accumulation_at_least", space="fishing", n=3)],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "At the start of each work phase, 1 food from the general supply if Fishing holds at least 3 food.",
 "implementation_status": "implemented",
        "tests": [
            case("D054-normal", {"fishing_accumulation": 3}, {"run_round": True},
                 {"food_delta": 1}),
            case("D054-not-triggered", {"fishing_accumulation": 2}, {"run_round": True},
                 {"food_delta": 0}),
        ],
    },
    "D055": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [gain("food", 1)],
                   cond=[cond("worker_space_used",
                              spaces=["vegetable_seeds", "pig_market", "cattle_market", "eastern_quarry"])],
                   freq="every_use", dur="permanent"),
        ],
        "checked_on": "2026-12-14",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-14",
                "note": "Agricola (Revised Edition) Unofficial Compendium v4.1; English card text and rulings",
            },
        ],
        "notes": "Each time you use an action space card on round spaces 8-11 (vegetable_seeds, pig_market, cattle_market, eastern_quarry), gain 1 additional food.",
        "implementation_status": "tested",
        "tests": [
            case("D055-normal", {"food": 0}, {"use_space": "vegetable_seeds"},
                 {"food_delta": 1}),
            case("D055-accumulation", {"food": 0}, {"use_space": "eastern_quarry"},
                 {"food_delta": 1}),
            case("D055-not-triggered", {"food": 0}, {"use_space": "western_quarry"},
                 {"food_delta": 0}),
        ],
    },
    "D057": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=1, rounds="remaining")]),
        ],
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 D057 entry lists Cost 2W 2V; BGA wiki 1 wood, 2 vegetables confirmed per PR #654 and 2026-12-04 human decision (BGA priority).",
            },
        ],
        "notes": "Place 1 food on each remaining round space. Cost 1 wood, 2 vegetables confirmed per PR #654 and 2026-12-04 human decision (BGA priority over Compendium v4.1 2W 2V).",
        "tests": [
            case("D057-normal", {"round": 9}, {"play": "D057"},
                 {"rounds_with_food": 5, "food_per_space": 1},
                 notes="Played in round 9: remaining unplayed round spaces are R10-R14 (5 spaces)."),
            case("D057-last-round", {"round": 14}, {"play": "D057"},
                 {"rounds_with_food": 0},
                 notes="Played in round 14: 0 remaining unplayed round spaces."),
        ],
    },
    "D061": {
        "post": "played_area",
        "effects": [
            effect("harvest_start", [gain("food", 2)],
                   cond=[cond("grain_field_count", n=3)],
                   freq="every_harvest", dur="permanent"),
        ],
        "notes": "At the start of each harvest, 2 food if you have at least 3 grain fields.",
 "implementation_status": "implemented",
        "tests": [
            case("D061-normal", {"grain_fields": 3}, {"run_harvest": True},
                 {"food_delta": 2}),
            case("D061-not-triggered", {"grain_fields": 2}, {"run_harvest": True},
                 {"food_delta": 0}),
        ],
    },
    "E001": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [stable(3, wood_cost=0)],
                   optional=True, decision="owner"),
        ],
        "notes": "Immediately build up to 3 stables for free; pass left.",
        "implementation_status": "in_progress",
        "tests": [
            case("E001-normal", {"stables": 0, "wood": 0}, {"play": "E001", "build": 3},
                 {"stables_delta": 3, "wood_delta": 0}),
            case("E001-partial", {"stables": 0, "wood": 0}, {"play": "E001", "build": 1},
                 {"stables_delta": 1, "wood_delta": 0}),
        ],
    },
    "E004": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("discard_field_grain", wood_per_grain=2)],
                   decision="owner"),
        ],
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 E004 entry: mandatory immediate removal of all grain from one field.",
            },
        ],
        "notes": "Discard all grain from one field to gain 2 wood per discarded grain; pass left. Web test status passed (2027-01-02, PR #4887): owner field selection via the mandatory farmland_plow decision (source_card E004), rejection of empty/unoffered/multi-field answers, pass-left, save/reload and replay are covered by tests/e004_thunderbolt.rs and tests/e2e/e004-thunderbolt.test.cjs.",
        "tests": [
            case("E004-normal", {"grain_on_one_field": 3}, {"play": "E004", "discard": 3},
                 {"grain_delta": -3, "wood_delta": 6}),
            case("E004-no-grain-field", {"grain_on_one_field": 0}, {"play": "E004"},
                 {"grain_delta": 0, "wood_delta": 0},
                 notes="Mandatory effect; if no field has grain, 0 grain removed and 0 wood gained."),
        ],
    },
    "E005": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("take_from_accumulations", count=2,
                                       distinct_types=True)],
                   decision="owner"),
        ],
        "notes": "Take exactly 1 each of 2 different building resources from accumulation spaces; pass left. With 3+ stocked building resource types, E005 pauses on the owner e005_night_loot decision and the Web UI lets the owner choose 2 types; with exactly 2 types the single legal pair resolves without a choice (can_defer_e005 requires available.len() > count). Invalid choices (same type, missing stock/offer, non-building, wrong count) are rejected atomically. B131 (Equipper) granted PlayMinorImprovement path: E005 is offered through B131 only with 2+ available types, rejects <2 atomically, auto-resolves at exactly 2, and with 3+ opens the same owner e005_night_loot child choice before passing left (B131 3/4-player grant). Known boundaries: the one-shot headless/CPU path resolves NightLoot with the deterministic default of the first two available types in priority order (Stone > Reed > Clay > Wood), while interactive/Web play pauses for the owner; this default is not an owner choice. Other granted-minor routes such as A096 ImprovementAction (and non-B131 granted minors) do not open this owner choice and remain a P2 follow-up. Covered by tests/e005_night_loot.rs (e005_b131_grant_owner_chooses_two_types_and_passes_left, e005_b131_grant_exactly_two_types_resolves_without_pause, e005_b131_grant_rejects_fewer_than_two_types_atomically, e005_rejects_non_owner_or_inactive_owner_answer), src/web/tests/e005.rs (e005_web_rejects_a_foreign_owners_night_loot_answer, e005_web_b131_grant_opens_owner_choice_and_drops_e005_below_two_types) and tests/e2e/e005-night-loot.test.cjs (E005: B131 granted play offers the owner choice, passes left, and survives save/reload). Web test status passed (2027-01-02, PR #4887; code HEAD 98abe52243 passed Rust CI, Browser UI E2E + Full Game, Pipeline Gates, Script test suites, Card and player audits, Card Japanese Effect Labels and Ledger pre-merge gate).",
        "tests": [
            case("E005-normal", {"forest_wood": 2, "clay_pit_clay": 1},
                 {"play": "E005", "take": ["wood", "clay"]},
                 {"wood_delta": 1, "clay_delta": 1,
                  "forest_wood_after": 1, "clay_pit_clay_after": 0}),
            case("E005-same-type", {"forest_wood": 2, "clay_pit_clay": 1},
                 {"play": "E005", "take": ["wood", "wood"]}, {"play_rejected": True}),
            case("E005-insufficient-types", {"forest_wood": 2, "clay_pit_clay": 0},
                 {"play": "E005", "take": ["wood", "clay"]}, {"play_rejected": True}),
        ],
    },
    "E006": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("gain_each_with_at_least",
                                       goods=["wood", "clay", "reed", "stone"],
                                       threshold=4, amount=1)]),
        ],
        "notes": "Gain 1 of each building resource already held 4 or more of; pass left.",
        "implementation_status": "implemented",
        "tests": [
            case("E006-normal", {"wood": 4, "clay": 3, "reed": 5, "stone": 0},
                 {"play": "E006"}, {"wood_delta": 1, "clay_delta": 0,
                                     "reed_delta": 1, "stone_delta": 0}),
            case("E006-zero", {"wood": 0, "clay": 0, "reed": 0, "stone": 0},
                 {"play": "E006"}, {"wood_delta": 0, "reed_delta": 0}),
        ],
    },
    "E007": {
        "implementation_status": "implemented",
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [gain("food", 4)])],
        "notes": "Gain 4 food; pass left.",
        "tests": [
            case("E007-normal", {"food": 0}, {"play": "E007"}, {"food_delta": 4}),
            case("E007-cost-and-pass", {"grain": 1, "food": 0}, {"play": "E007"},
                 {"play_legal": True, "grain_delta": -1, "food_delta": 4,
                  "post_play": "left_neighbor_hand"},
                 "legal_play"),
        ],
    },
    "E008": {
        "implementation_status": "implemented",
        "post": "left_neighbor_hand",
        "effects": [effect("on_play", [gain("vegetable", 1)])],
        "notes": "Gain 1 vegetable; pass left.",
        "tests": [
            case("E008-normal", {"vegetable": 0}, {"play": "E008"},
                 {"vegetable_delta": 1}),
            case("E008-cost-and-pass", {"food": 2, "vegetable": 0}, {"play": "E008"},
                 {"play_legal": True, "food_delta": -2, "vegetable_delta": 1,
                  "post_play": "left_neighbor_hand"},
                 "legal_play"),
        ],
    },
    "E009": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [choice(options=[
                       {"kind": "exchange",
                        "give": [{"resource_group": "building_resources",
                                  "allowed_goods": ["wood", "clay", "reed", "stone"],
                                  "total_count": 2, "allow_mixed": True}],
                        "receive": [{"good": "sheep", "amount": 1}]},
                       {"kind": "exchange",
                        "give": [{"resource_group": "building_resources",
                                  "allowed_goods": ["wood", "clay", "reed", "stone"],
                                  "total_count": 3, "allow_mixed": True}],
                        "receive": [{"good": "boar", "amount": 1}]},
                       {"kind": "exchange",
                        "give": [{"resource_group": "building_resources",
                                  "allowed_goods": ["wood", "clay", "reed", "stone"],
                                  "total_count": 4, "allow_mixed": True}],
                        "receive": [{"good": "cattle", "amount": 1}]},
                   ], max_uses=2, allow_repeat_option=True)],
                   optional=True, decision="owner",
                   notes="At most two independent exchanges; mixed building resources are legal and the same option can be repeated."),
        ],
        "notes": "Up to twice: spend any combination of 2/3/4 building resources for 1 sheep/wild boar/cattle respectively; pass left.",
        "tests": [
            case("E009-mixed-2", {"wood": 1, "reed": 1},
                 {"play": "E009", "exchanges": [{"option": 0, "give": {"wood": 1, "reed": 1}}]},
                 {"wood_delta": -1, "reed_delta": -1, "sheep_delta": 1}),
            case("E009-double-same-option", {"wood": 4},
                 {"play": "E009", "exchanges": [
                     {"option": 0, "give": {"wood": 2}},
                     {"option": 0, "give": {"wood": 2}}]},
                 {"wood_delta": -4, "sheep_delta": 2}),
            case("E009-mixed-3-4", {"wood": 2, "clay": 3, "stone": 2},
                 {"play": "E009", "exchanges": [
                     {"option": 1, "give": {"wood": 1, "clay": 2}},
                     {"option": 2, "give": {"wood": 1, "clay": 1, "stone": 2}}]},
                 {"wood_delta": -2, "clay_delta": -3, "stone_delta": -2,
                  "boar_delta": 1, "cattle_delta": 1}),
            case("E009-declined", {"wood": 2},
                 {"play": "E009", "exchanges": []},
                 {"wood_delta": 0, "sheep_delta": 0}),
            case("E009-third-exchange-rejected", {"wood": 6},
                 {"play": "E009", "exchanges": [
                     {"option": 0, "give": {"wood": 2}},
                     {"option": 0, "give": {"wood": 2}},
                     {"option": 0, "give": {"wood": 2}}]},
                 {"play_rejected": True}),
        ],
    },
    "E013": {
        "post": "played_area",
        "implementation_status": "in_progress",
        "effects": [
            effect("passive", [action("renovation", requires_person=False,
                                      house_from="clay", house_to="stone")],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "At any time, renovate from a clay house to stone without placing a person (normal cost). The current Web implementation opens the option on the owner's normal anytime action window. The free renovation has its own ordered continuation; verify the interaction and test results before marking it tested.",
        "tests": [
            case("E013-normal", {"house": "clay", "stone": 2, "people": 0},
                 {"play": "E013", "renovate": True},
                 {"house": "stone", "person_placed": 0}),
            case("E013-wrong-house", {"house": "wood"}, {"renovate": True},
                 {"renovation_allowed": False}),
        ],
    },
    "E016": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("free_outer_edge_fences")],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "Fences on the outer edge of the farmyard cost no wood. Requires all animal types (sheep, boar and cattle) on play.",
        "tests": [
            case("E016-normal", {"outer_edge_fences": 2, "wood": 0},
                 {"play": "E016", "build_fences": 2},
                 {"wood_delta": 0, "fences_built": 2}),
            case("E016-inner", {"inner_fences": 2, "wood": 2},
                 {"build_fences": 2},
                 {"wood_delta": -2, "fences_built": 2}),
            case("E016-not-triggered", {"animal_types": 2},
                 {"play": "E016"}, {"play_rejected": True}),
        ],
    },
    "E022": {
        "post": "played_area",
        "checked_on": "2026-12-26",
        "status": "needs_resolution",
        "unresolved": [
            "effects[1] timing (V10): the printed 'once per round' names no window; the engine offers the use on the owner's own turn (before/after work) only. Whether it may also be used outside the owner's turn or after the work phase ends is not settled by the printed text; the round the card is played is covered (BGA forum p=256451, platform-official).",
            "effects[1].steps[1] person lifecycle (V05): the guest is the E093/E125 round-only person (work_quota + 1 plus a ReturnToSupply temporary-worker ledger entry, family < 5). The printed return at the returning-home phase and the guest's exemption from harvest feeding follow docs/rule-decisions.md 2026-12-24/25; the BGA game-help feeding note for extra workers is not reconciled with that ruling.",
            "effects[0] stored food (V07): food placed on the card is held in public.card_accumulations and is never available for family feeding; the printed text does not say what happens to food left on the card at game end, so the engine keeps it (no scoring, no return)."
        ],
        "extra_references": [
            {
                "url": "https://sl.boardgamearena.com/forum/viewtopic.php?p=256451",
                "language": "en",
                "checked_on": "2026-12-14",
                "note": "BGA forum Banlist Discussion confirming Guest Room can be used in the same round it is played"
            }
        ],
        "effects": [
            effect("on_play", [special("place_food_on_card", any_amount=True)],
                   optional=True, decision="owner",
                   notes="On play the owner immediately places any amount of food from the supply (including 0) on this card. Implemented as the post-work AfterCardPlay ChooseGain offer (one option per amount 0..=supply) whose answer moves the food from the supply onto the card's own counter."),
            effect("anytime", [spend("food", 1, source="card"),
                               action("place_person")],
                   optional=True, freq="once_per_round", dur="permanent", order=1,
                   decision="owner",
                   notes="Once per round, including the round the card is played (BGA forum p=256451), the owner may discard 1 food from this card to place one person from the personal supply in that round. Implemented as V10 Anytime (OwnTurnBeforeWork/OwnTurnAfterWork) with AnytimeActionKind::SpendCardCounterForTemporaryWorker; the person is the E093/E125 round-only guest (work_quota + 1 plus a ReturnToSupply ledger entry, family < 5)."),
        ],
        "notes": "Cost 4 wood + 1 reed, no prereqs, 0 VP, played area. Half 1 is the on-play ChooseGain food placement (src/card_events::e022_food_on_card_decision, queued from engine::card_hooks and model::pending_resume::post_work, resolved in model::pending_resume into public.card_accumulations). Half 2 is the V10 Anytime tail variant AnytimeActionKind::SpendCardCounterForTemporaryWorker executed in engine/anytime.rs (discard 1 stored food -> work_quota + 1 plus a ReturnToSupply temporary worker). Sources: printed text, Revised Edition Compendium v4.1 (unofficial), BGA card wiki https://agricola.cloudfree.jp/?p=2731 (unofficial, updated 2024-10-10), BGA forum https://sl.boardgamearena.com/forum/viewtopic.php?p=256451 (platform-official) and the official BGA game help ban list. Spec-only gap: the BGA help list bans E022 in ranked play; the engine still deals it like other ban:strong cards.",
        "tests": [
            case("E022-normal", {"food": 4}, {"play": "E022", "place": 4},
                 {"food_on_card": 4, "food_delta": -4}),
            case("E022-use", {"food_on_card": 1, "persons_in_supply": 1}, {"use_card": True},
                 {"food_on_card": 0, "person_placed": 1}),
            case("E022-empty", {"food_on_card": 0, "persons_in_supply": 1}, {"use_card": True},
                 {"person_placed": 0}),
            case("E022-no-supply-person", {"food_on_card": 2, "persons_in_supply": 0}, {"use_card": True},
                 {"food_on_card": 2, "person_placed": 0}),
        ],
    },
    "E024": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("allow_major_via_minor", improvements="any")],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "When a Minor Improvement action is granted, may build a major improvement instead.",
        "implementation_status": "implemented",
        "tests": [
            case("E024-normal", {"hand": ["clay_oven"]}, {"use_space": "minor_improvement"},
                 {"can_build_any_major": True}),
            case("E024-without-card", {"hand": ["clay_oven"]}, {"use_space": "minor_improvement"},
                 {"can_build_any_major": False}),
        ],
    },
    "E025": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("run_field_phase", only_owner=True)]),
        ],
        "notes": "Immediately run the field phase of the harvest for the owner's farm only.",
        "tests": [
            case("E025-normal", {"sown_grain": 2}, {"play": "E025"},
                 {"grain_delta": 2, "fields_harvested": True}),
            case("E025-no-crops", {"sown_grain": 0}, {"play": "E025"},
                 {"grain_delta": 0}),
        ],
    },
    "E026": {
        "implementation_status": "in_progress",
        "post": "played_area",
        "effects": [
            effect("after_work_phase", [action("sow")],
                   cond=[cond("round_in", values=[7, 9])],
                   optional=True, freq="every_round", dur="permanent", decision="owner"),
        ],
        "notes": "At the end of the work phase in rounds 7 and 9, may sow without placing a person.",
        "tests": [
            case("E026-round7", {"round": 7}, {"end_work_phase": True},
                 {"sow_granted": True}),
            case("E026-round8", {"round": 8}, {"end_work_phase": True},
                 {"sow_granted": False}),
        ],
    },
    "E028": {
        "implementation_status": "in_progress",
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", marker_kind="occupation_marker", rounds=3)]),
            effect("round_start", [action("play_occupation", free=True)],
                   cond=[cond("round_space_has_marker", kind="occupation_marker")],
                   optional=True, freq="every_round", dur="permanent", order=1,
                   decision="owner"),
        ],
        "notes": "Reserve exactly the round current_round+3; at its start the owner may play 1 occupation without the Lessons action surcharge. The occupation's own printed cost and prerequisites still apply. Engine reservation delivery is supported; Web/CPU decision presentation remains outside this card-definition change.",
        "tests": [
            case("E028-normal", {"round": 4}, {"play": "E028"},
                 {"marked_round": 7}),
            case("E028-round", {"current_round": 7, "marker": True}, {"start_round": 7},
                 {"free_occupation_granted": True}),
            case("E028-not-triggered", {"current_round": 7, "marker": False},
                 {"start_round": 7}, {"free_occupation_granted": False}),
        ],
    },
    "E029": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [],
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/E029.jpg",
                "language": "ja",
                "checked_on": "2026-12-15",
                "note": "Card face reproduced by the BGA wiki; current Day Laborer prerequisite, no cost and 2 points.",
            },
            {
                "url": "https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf",
                "language": "en",
                "checked_on": "2026-12-15",
                "note": "Publisher rules p. 6: workers remain on action spaces during work and return home at the end of the round.",
            },
        ],
        "notes": "Free to play while the owner has a person on Day Laborer. Worth 2 printed points, with no additional effect.",
        "tests": [
            case("E029-normal", {"own_worker_on_day_laborer": True, "points": 0},
                 {"play": "E029"}, {"points_delta": 2, "post_play": "played_area"}),
            case("E029-prereq-fail", {"own_worker_on_day_laborer": False},
                 {"play": "E029"}, {"play_legal": False},
                 "legal_play", "The owner must currently occupy Day Laborer."),
            case("E029-other-owner", {"own_worker_on_day_laborer": False, "other_worker_on_day_laborer": True},
                 {"play": "E029"}, {"play_legal": False}, "legal_play"),
            case("E029-past-visit", {"own_worker_used_day_laborer_in_previous_round": True, "own_worker_on_day_laborer": False},
                 {"play": "E029"}, {"play_legal": False}, "legal_play"),
        ],
    },
    "E031": {
        "implementation_status": "in_progress",
        "post": "played_area",
        "effects": [
            effect("after_improvement", [special("place_reed_for_point", max="room_count")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After building an improvement, may place 1 reed on the card for 1 point; capped at the number of rooms.",
        "tests": [
            case("E031-normal", {"rooms": 3, "reeds_placed": 1}, {"play_improvement": "B037"},
                 {"points_delta": 1, "reeds_placed": 2}),
            case("E031-cap", {"rooms": 2, "reeds_placed": 2}, {"play_improvement": "B037"},
                 {"points_delta": 0, "reeds_placed": 2}),
        ],
    },
    "E032": {
        "post": "played_area",
        "effects": [
            effect("end_scoring", [points(per(count("column_with_room"), 1))],
                   freq="end_of_game", dur="permanent", snap="live_state"),
        ],
        "notes": "At scoring, 1 point for each of the 5 farmyard columns that contains at least one room.",
        "implementation_status": "implemented",
        "tests": [
            case("E032-normal", {"columns_with_room": 3}, {"end_scoring": True},
                 {"points_delta": 3}),
            case("E032-zero", {"columns_with_room": 0}, {"end_scoring": True},
                 {"points_delta": 0}),
        ],
    },
    "E033": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("disable_one_stable_pasture")],
                   freq="always", dur="permanent", snap="live_state"),
            effect("after_worker_space", [points(1)],
                   cond=[cond("takes_reed_or_stone_from_space", goods=["reed"])],
                   freq="every_use", dur="permanent", order=1),
        ],
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 E033 entry: Each time you get reed from an action space, you get 1 bonus point.",
            },
        ],
        "notes": "Requires 1 fenced stable. One pasture with a stable cannot hold animals; each time you get reed from any action space (Reed Bank, or Resource Market in 3p reed choice / 4p) gives 1 bonus point.",
        "tests": [
            case("E033-normal", {"pastures_with_stable": 2}, {"play": "E033"},
                 {"usable_pastures_with_stable": 1}),
            case("E033-no-fenced-stable", {"pastures_with_stable": 0}, {"play": "E033"},
                 {"play_rejected": True}),
            case("E033-point", {"points": 0}, {"use_space": "reed_bank"},
                 {"points_delta": 1}),
            case("E033-resource-market-reed", {"players": 3, "points": 0},
                 {"use_space": "resource_market", "choice": "reed"},
                 {"points_delta": 1}),
            case("E033-resource-market-stone", {"players": 3, "points": 0},
                 {"use_space": "resource_market", "choice": "stone"},
                 {"points_delta": 0}),
            case("E033-not-triggered", {"points": 0}, {"use_space": "forest"},
                 {"points_delta": 0}),
        ],
    },
    "E034": {
        "post": "played_area",
        "effects": [
            effect("end_scoring", [points(2)],
                   cond=[cond("farmyard_all_used")],
                   freq="end_of_game", dur="permanent", snap="live_state"),
        ],
        "notes": "At scoring, 2 bonus points if every farmyard space is used.",
        "implementation_status": "implemented",
        "tests": [
            case("E034-normal", {"unused_farmyard_spaces": 0}, {"end_scoring": True},
                 {"points_delta": 2}),
            case("E034-not-triggered", {"unused_farmyard_spaces": 1}, {"end_scoring": True},
                 {"points_delta": 0}),
        ],
    },
    "E035": {
        "post": "played_area",
        "effects": [
            effect("end_scoring",
                   [points(table("family", {"4": 2, "3": 3, "2": 5}))],
                   freq="end_of_game", dur="permanent", snap="live_state"),
        ],
        "notes": "At scoring, 2/3/5 bonus points for exactly 4/3/2 family members.",
        "implementation_status": "implemented",
        "tests": [
            case("E035-four", {"family": 4}, {"end_scoring": True}, {"points_delta": 2}),
            case("E035-two", {"family": 2}, {"end_scoring": True}, {"points_delta": 5}),
            case("E035-five", {"family": 5}, {"end_scoring": True}, {"points_delta": 0}),
        ],
    },
    "E036": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("require_empty_pasture", count=1)],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "At least one pasture must stay empty until the end of the game. Requires one pasture on play.",
        "tests": [
            case("E036-normal", {"pastures": 2, "empty_pastures": 1}, {"play": "E036"},
                 {"state_valid": True}),
            case("E036-violation", {"pastures": 2, "empty_pastures": 0}, {"play": "E036"},
                 {"state_valid": False}),
            case("E036-not-triggered", {"pastures": 0, "wood": 1}, {"play": "E036"},
                 {"play_rejected": True}),
        ],
    },
    "E037": {
        "post": "played_area",
        "implementation_status": "tested",
        "status": "bga_checked",
        "unresolved": [],
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-03",
                "note": "Agricola (Revised Edition) Unofficial Compendium v4.1; English card text and rulings",
            },
        ],
        "effects": [
            effect("on_play", [gain("food", 1)], order=0),
            effect("end_scoring", [points(3)],
                   cond=[cond("animal_count_at_most", animal="cattle", n=0)],
                   freq="end_of_game", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Resolved JA/EN discrepancy via Compendium v4.1: English card text confirms immediate +1 food on play (omitted in JA wiki summary), plus 3 bonus points at scoring if you have 0 cattle.",
        "tests": [
            case("E037-on-play-food", {"cattle": 1}, {"play_card": {"card_id": "E037"}},
                 {"owner_resources": {"food": 1}},
                 notes="Immediate +1 food on play confirmed from English card text (Compendium v4.1)."),
            case("E037-normal", {"cattle": 0}, {"end_scoring": True}, {"points_delta": 3}),
            case("E037-not-triggered", {"cattle": 1}, {"end_scoring": True},
                 {"points_delta": 0}),
        ],
    },
    "E038": {
        "implementation_status": "in_progress",
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [special("place_up_to_two_wood_on_card")],
                   cond=[cond("worker_space_used", space="fishing")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
            effect("end_scoring",
                   [points({"op": "custom",
                            "args": ["wood_points_excluding_1_4_7_10",
                                     {"op": "count", "args": ["wood_on_card"]}]})],
                   freq="end_of_game", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Fishing lets you place up to 2 wood on the card; at scoring each placed wood scores 1 point except the 1st, 4th, 7th and 10th. Play prerequisite 3 occupations added from the ledger/wiki.",
        "tests": [
            case("E038-normal", {"wood": 2}, {"use_space": "fishing"},
                 {"wood_on_card_delta": 2}),
            case("E038-score-3", {"wood_on_card": 3}, {"end_scoring": True},
                 {"points_delta": 2}),
            case("E038-score-4", {"wood_on_card": 4}, {"end_scoring": True},
                 {"points_delta": 2}),
        ],
    },
    "E039": {
        "post": "played_area",
        "effects": [
            effect("harvest_feeding",
                   [choice(options=[{"kind": "exchange",
                                     "give": [{"good": "clay", "amount": 1}],
                                     "receive": [{"good": "food", "amount": 2}]},
                                    {"kind": "gain_points", "points": 1,
                                     "cost": [{"good": "clay", "amount": 1}]}])],
                   optional=True, freq="every_harvest", dur="permanent",
                   decision="owner"),
        ],
        "notes": "解釈確定（台帳card_textとBGA wikiカードページ https://agricola.cloudfree.jp/?p=2714（非公式ファンwiki、2024-10-10最終更新）を照合）: 各収穫の食料供給フェイズに、レンガちょうど1を食料2かボーナス1点のどちらか一方に換えることができる（任意）。回数は収穫ごとに1回で、食料2／ボーナス1点／見送りの単一選択とし、同一収穫内での繰り返しは不可。レンガが無い場合は交換不成立（部分交換なし）。サブフェイズは印刷文「各収穫時に」が無指定のため、同一文言のE153石の彫刻家で確定した食料供給フェイズ解釈（得た食料を同一収穫の食料供給に使える）を踏襲し、triggerを harvest_feeding とする。実装は既存のFeedingExchangeOption（2つの選択肢）とFeedingPlan::e039_paintbrushで表現し、新規語彙は追加しない。実行は threshold_and_cache_ops::apply_e039_paintbrush_harvest を harvest::execute_harvest_feeding_exchanges から呼ぶ。定義は src/cards/per_card/e039.rs。",
        "tests": [
            case("E039-food", {"clay": 1}, {"run_harvest": True, "choose": "food"},
                 {"clay_delta": -1, "food_delta": 2}),
            case("E039-point", {"clay": 1}, {"run_harvest": True, "choose": "point"},
                 {"clay_delta": -1, "points_delta": 1}),
            case("E039-no-clay", {"clay": 0}, {"run_harvest": True, "choose": "food"},
                 {"clay_delta": 0, "food_delta": 0}),
        ],
    },
    "D062": {
            "post": "played_area",
            "effects": [
                effect("on_play", [gain("food", 2)]),
                effect("harvest_feeding",
                       [choice(options=[
                           {"kind": "exchange",
                            "give": [{"good": "grain", "amount": 2}],
                            "receive": [{"good": "food", "amount": 3}]},
                           {"kind": "exchange",
                            "give": [{"good": "grain", "amount": 3}],
                            "receive": [{"good": "food", "amount": 6}]},
                           {"kind": "exchange",
                            "give": [{"good": "grain", "amount": 4}],
                            "receive": [{"good": "food", "amount": 9}]},
                       ], max_uses=1)],
                       optional=True, freq="every_harvest", dur="permanent", order=1,
                       decision="owner",
                       notes="Select one linked amount pair, then validate grain payment before awarding food."),
            ],
            "notes": "Gain 2 food on play; in each feeding phase exchange exactly 2/3/4 grain for 3/6/9 food by one shared choice.",
            "implementation_status": "in_progress",
            "tests": [
            case("D062-normal", {"food": 0}, {"play": "D062"}, {"food_delta": 2}),
            case("D062-exchange-2", {"grain": 2}, {"run_harvest": True, "exchange": 2},
                 {"grain_delta": -2, "food_delta": 3}),
            case("D062-exchange-3", {"grain": 3}, {"run_harvest": True, "exchange": 3},
                 {"grain_delta": -3, "food_delta": 6}),
            case("D062-exchange-4", {"grain": 4}, {"run_harvest": True, "exchange": 4},
                 {"grain_delta": -4, "food_delta": 9}),
            case("D062-not-enough", {"grain": 1}, {"run_harvest": True, "exchange": 2},
                 {"grain_delta": 0, "food_delta": 0}),
        ],
    },
    "D063": {
        "post": "played_area",
        "effects": [
            effect("harvest_field_phase",
                   [gain("food", per(count("harvested_field_adjacent_house"), 1))],
                   freq="every_harvest", dur="permanent"),
        ],
        "notes": "Field phase: 1 food per harvested field tile orthogonally adjacent to the house.",
 "implementation_status": "implemented",
        "tests": [
            case("D063-normal", {"harvested_fields_adjacent_house": 2},
                 {"run_harvest": True}, {"food_delta": 2}),
            case("D063-zero", {"harvested_fields_adjacent_house": 0},
                 {"run_harvest": True}, {"food_delta": 0}),
        ],
    },
    "D065": {
        "post": "played_area",
        "effects": [
            effect("harvest_field_phase", [gain("grain", 1)],
                   cond=[cond("grain_harvested_at_least", n=2)],
                   freq="every_harvest", dur="permanent"),
        ],
        "notes": "Field phase: 1 extra grain from the general supply when at least 2 grain are harvested.",
 "implementation_status": "implemented",
        "tests": [
            case("D065-normal", {"grain_harvested": 2}, {"run_harvest": True},
                 {"grain_delta": 1}),
            case("D065-boundary", {"grain_harvested": 1}, {"run_harvest": True},
                 {"grain_delta": 0}),
        ],
    },
    "D066": {
        "post": "played_area",
        "effects": [
            effect("before_bake_bread",
                   [exchange(give=[{"good": "clay", "amount": 1}],
                             receive=[{"good": "grain", "amount": 1}])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Before each Bake Bread action: may exchange exactly 1 clay for 1 grain.",
        "tests": [
            case("D066-normal", {"clay": 1, "grain": 0}, {"bake_bread": 1, "exchange": True},
                 {"clay_delta": -1, "grain_delta": 1}),
            case("D066-declined", {"clay": 1}, {"bake_bread": 1, "exchange": False},
                 {"clay_delta": 0, "grain_delta": 0}),
            case("D066-not-triggered", {"clay": 1}, {"use_space": "forest", "exchange": True},
                 {"clay_delta": 0}),
        ],
    },
    "D070": {
        "post": "played_area",
        "post_notes": "Not a traveling card: the official appendix restricts the pass-left move to the per-deck cards 001-009, so this card stays face-up in its owner's played area (Issue #715).",
        "effects": [
            effect(
                "harvest_field_phase",
                [
                    {
                        "operation": "other",
                        "target": "owner",
                        "params": {
                            "kind": "choice",
                            "options": [
                                {
                                    "action": "pay_and_gain_vegetable",
                                    "cost": {"good": "grain", "amount": 1},
                                    "effect": {
                                        "operation": "other",
                                        "params": {
                                            "kind": "add_good_to_single_crop_type_fields",
                                            "crop_type": "vegetable",
                                            "amount_per_field": 1,
                                            "max_fields": 2,
                                            "same_type": True,
                                        },
                                    },
                                },
                                {
                                    "action": "decline",
                                    "effect": None,
                                },
                            ],
                        },
                    }
                ],
                optional=True,
                freq="every_harvest",
                dur="instant",
                snap="before_event",
                decision="owner",
            ),
        ],
        "status": "bga_checked",
        "unresolved": [],
        "checked_on": "2026-12-15",
        "implementation_status": "tested",
        "notes": "Cost: none. Prereq: 2 fields. Before each harvest field phase, may pay 1 grain from supply to place 1 vegetable on up to 2 fields with vegetables (at most 1 per field; 1 field or decline allowed).",
        "tests": [
            case(
                "D070-pay-grain-gain-vegetable",
                {"grain": 1, "vegetable_fields": 2},
                {"run_harvest": True, "d070_fields": [2, 3]},
                {"grain_delta": -1, "field_vegetable_delta": 2},
            ),
            case(
                "D070-one-field",
                {"grain": 1, "vegetable_fields": 2},
                {"run_harvest": True, "d070_fields": [2]},
                {"grain_delta": -1, "field_vegetable_delta": 1},
            ),
            case(
                "D070-decline",
                {"grain": 1, "vegetable_fields": 2},
                {"run_harvest": True, "d070_fields": []},
                {"grain_delta": 0, "field_vegetable_delta": 0},
            ),
            case(
                "D070-insufficient-grain",
                {"grain": 0, "vegetable_fields": 2},
                {"run_harvest": True, "d070_fields": [2]},
                {"effect_rejected": True, "reason": "insufficient grain to pay cost"},
            ),
        ],
    },
    "D078": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_on_round_spaces", good="reed", amount=1, rounds=3)]),
        ],
        "notes": "Place 1 reed on each of the next 3 round spaces.",
        "tests": [
            case("D078-normal", {"round": 5}, {"play": "D078"},
                 {"rounds_with_reed": 3, "reed_per_space": 1}),
            case("D078-late", {"round": 13}, {"play": "D078"},
                 {"rounds_with_reed": 2}),
        ],
    },
    "D079": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("round_end",
                   [gain("stone", per(count("vegetable_field"), 1)),
                    gain("wood", per(count("vegetable_in_supply"), 1))],
                   cond=[cond("round_in", values=[8, 10, 12])],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "At the end of rounds 8, 10 and 12: 1 stone per vegetable field and 1 wood per vegetable in supply.",
        "tests": [
            case("D079-normal", {"round": 8, "vegetable_fields": 2, "vegetable": 3},
                 {"run_round": True}, {"stone_delta": 2, "wood_delta": 3}),
            case("D079-not-triggered", {"round": 9, "vegetable_fields": 2, "vegetable": 3},
                 {"run_round": True}, {"stone_delta": 0, "wood_delta": 0}),
        ],
    },
    "D081": {
        "post": "played_area",
        "effects": [
            effect("after_renovation",
                   [discount_cost(good="reed", amount=1, scope="renovation"),
                    gain("stone", 1)],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each renovation costs 1 less reed and gives 1 stone at the end of the action.",
 "implementation_status": "implemented",
        "tests": [
            case("D081-normal", {"house": "wood", "reed": 1, "stone": 0},
                 {"renovate": 1}, {"reed_delta": 0, "stone_delta": 1}),
            case("D081-stone-house", {"house": "clay", "reed": 2, "stone": 0},
                 {"renovate": 1}, {"reed_delta": -1, "stone_delta": 1}),
        ],
    },
    "D083": {
        "post": "played_area",
        "status": "needs_resolution",
        "unresolved": [
            "play.cost: the wiki shows only alternative costs (2 food / 1 grain); the base resource cost is not stated"
        ],
        "effects": [
            effect("after_worker_space", [gain("boar", 1)],
                   cond=[cond("worker_space_used", space="fencing")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each Fencing action also gives 1 wild boar. Cost unresolved: the wiki lists only alternative costs.",
        "tests": [
            case("D083-normal", {"boar": 0}, {"use_space": "fencing"},
                 {"boar_delta": 1}),
            case("D083-not-triggered", {"boar": 0}, {"use_space": "forest"},
                 {"boar_delta": 0}),
        ],
    },
    "D084": {
            "post": "played_area",
            "effects": [
                effect("on_play", [gain("sheep", 1)]),
                effect("harvest_feeding",
                       [exchange(give=[{"good": "vegetable", "amount": 1}],
                                 receive=[{"good": "animal_of_owned_type", "amount": 1}])],
                       optional=True, freq="every_harvest", dur="permanent", order=1,
                       decision="owner"),
            ],
            "notes": "Gain 1 sheep on play; each feeding phase may turn 1 vegetable into an animal of a type already owned.",
            "implementation_status": "implemented",
            "tests": [
            case("D084-normal", {"sheep": 0}, {"play": "D084"}, {"sheep_delta": 1}),
            case("D084-exchange", {"vegetable": 1, "owned_animal_types": ["sheep"]},
                 {"run_harvest": True, "exchange": True},
                 {"vegetable_delta": -1, "sheep_delta": 1}),
            case("D084-not-triggered", {"vegetable": 1, "owned_animal_types": []},
                 {"run_harvest": True, "exchange": True}, {"vegetable_delta": 0}),
        ],
    },
    "E040": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("stack_goods_on_card",
                                       goods=["vegetable", "stone", "grain", "stone", "grain"])]),
            effect("after_worker_space", [special("take_top_good_from_card")],
                   cond=[cond("worker_space_used", space="day_laborer")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Stack vegetable, stone, grain, stone, grain (bottom to top); each Day Laborer use takes the top good.",
        "tests": [
            case("E040-normal", {"stack": ["vegetable", "stone", "grain", "stone", "grain"]},
                 {"play": "E040"}, {"stack_size": 5}),
            case("E040-take", {"stack": ["vegetable", "stone", "grain", "stone", "grain"]},
                 {"use_space": "day_laborer"}, {"gained": "grain", "stack_size": 4}),
        ],
    },
    "E041": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=1, rounds="remaining_even"),
                    special("place_on_round_spaces", good="clay", amount=1, rounds="remaining_even")],
                   notes="food first, then clay, alternating over remaining even rounds"),
        ],
        "notes": "Alternate 1 food and 1 clay on each remaining even round space, starting with food.",
        "tests": [
            case("E041-normal", {"round": 5, "cards_in_play": 5}, {"play": "E041"},
                 {"even_rounds_marked": 5}),
            case("E041-last", {"round": 14, "cards_in_play": 5}, {"play": "E041"},
                 {"even_rounds_marked": 1}),
        ],
    },
    "E042": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", amounts=[{"good": "cattle", "amount": 1},
                                                             {"good": "grain", "amount": 1},
                                                             {"good": "cattle", "amount": 1}])]),
        ],
        "notes": "Place 1 cattle, 1 grain and 1 cattle on the next 3 round spaces in that order.",
        "tests": [
            case("E042-normal", {"round": 5}, {"play": "E042"},
                 {"round_space_goods": ["cattle", "grain", "cattle"]}),
            case("E042-late", {"round": 13}, {"play": "E042"},
                 {"round_space_goods": ["cattle"]}),
        ],
    },
    "E043": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=1,
                            rounds=threshold_table("stable", [(1, 2), (2, 3), (3, 4), (4, 5)]))]),
        ],
        "notes": "With 1/2/3/4 stables, place 1 food on each of the next 2/3/4/5 round spaces.",
        "tests": [
            case("E043-normal", {"stables": 2}, {"play": "E043"}, {"rounds_with_food": 3}),
            case("E043-four", {"stables": 4}, {"play": "E043"}, {"rounds_with_food": 5}),
        ],
    },
    "E044": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=1, rounds="remaining_odd")]),
        ],
        "notes": "Place 1 food on each remaining odd-numbered round space.",
        "tests": [
            case("E044-normal", {"round": 6}, {"play": "E044"}, {"odd_rounds_marked": 5}),
            case("E044-last", {"round": 13}, {"play": "E044"}, {"odd_rounds_marked": 1}),
        ],
    },
    "E045": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=1, rounds="remaining_even")]),
        ],
        "notes": "Place 1 food on each remaining even-numbered round space.",
        "tests": [
            case("E045-normal", {"round": 5}, {"play": "E045"}, {"even_rounds_marked": 5}),
            case("E045-last", {"round": 14}, {"play": "E045"}, {"even_rounds_marked": 1}),
        ],
    },
    "E046": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_on_round_spaces", good="food", amount=1, rounds=2)]),
        ],
        "notes": "Place 1 food on each of the next 2 round spaces.",
        "tests": [
            case("E046-normal", {"round": 8}, {"play": "E046"}, {"rounds_with_food": 2}),
            case("E046-last", {"round": 14}, {"play": "E046"}, {"rounds_with_food": 1}),
        ],
    },
    "E048": {
        "post": "played_area",
        "status": "needs_resolution",
        "unresolved": [
            "play.cost: the wiki shows only the alternative cost (2 wood + 2 clay); the base resource cost is not stated"
        ],
        "effects": [
            effect("harvest_feeding", [gain("food", table("house", {"clay": 1, "stone": 2}))],
                   freq="every_harvest", dur="permanent"),
        ],
        "notes": "Feeding phase: 1 food in a clay house, 2 in a stone house.",
        "tests": [
            case("E048-clay", {"house": "clay"}, {"run_harvest": True}, {"food_delta": 1}),
            case("E048-stone", {"house": "stone"}, {"run_harvest": True}, {"food_delta": 2}),
            case("E048-wood", {"house": "wood"}, {"run_harvest": True}, {"food_delta": 0}),
        ],
    },
    "A001": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [stable(1, wood_cost=0,
                                      placement_scope="one_cell_pasture",
                                      pasture_size=1)],
                   cond=[cond("pasture_size", n=1)],
                   optional=True, decision="owner"),
        ],
        "notes": "May build 1 free stable only on the exact cell of a fenced one-cell pasture; pass left.",
        "implementation_status": "in_progress",
        "tests": [
            case("A001-normal", {"pastures": [{"cells": [4]}], "stables": 0},
                 {"play": "A001", "build_stable_cell": 4},
                 {"stables_delta": 1, "wood_delta": 0, "stable_cells": [4]}),
            case("A001-not-triggered", {"pastures": [{"cells": [4, 5]}], "stables": 0},
                 {"play": "A001", "build_stable_cell": 4}, {"stables_delta": 0}),
            case("A001-outside-pasture", {"pastures": [{"cells": [4]}], "stables": 0},
                 {"play": "A001", "build_stable_cell": 5},
                 {"stable_build_rejected": True, "stables_delta": 0}),
        ],
    },
    "A006": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [
                special("gain_matching_improvement",
                        pairs=[{"improvement": "well", "good": "stone"},
                               {"improvement": "joinery", "good": "wood"},
                               {"improvement": "pottery", "good": "clay"},
                               {"improvement": "basketmakers_workshop", "good": "reed"}])]),
        ],
        "notes": "For each owned Well/Joinery/Pottery/Basketmaker's Workshop, gain 1 stone/wood/clay/reed; pass left.",
        "implementation_status": "tested",
        "tests": [
            case("A006-normal", {"owned_majors": ["well", "pottery"]}, {"play": "A006"},
                 {"stone_delta": 1, "clay_delta": 1}),
            case("A006-zero", {"owned_majors": []}, {"play": "A006"}, {"stone_delta": 0}),
        ],
    },
    "B008": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [gain("vegetable", 1)]),
        ],
        "notes": "Pay the printed 1 grain when playing B008, then gain 1 vegetable immediately and pass the card left without another payment. Lookout Games, Agricola Revised Edition rulebook, p. 11, illustrates B008.",
        "implementation_status": "implemented",
        "tests": [
            case("B008-normal", {"grain": 1}, {"play": "B008", "space": "meeting_place"},
                 {"grain_delta": -1, "vegetable_delta": 1, "pass_to_left": True},
                 scope="integration"),
            case("B008-not-triggered", {"grain": 0}, {"play": "B008", "space": "meeting_place"},
                 {"grain_delta": 0, "vegetable_delta": 0, "legal": False,
                  "card_remains_in_hand": True}, scope="legal_play"),
        ],
    },
    "C010": {
        "post": "played_area",
        "effects": [
            effect("passive", [capacity(scope="house", person_capacity=1)],
                   cond=[cond("room_count", n=4)],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "Requires 2 major improvements. Exactly four physical rooms can hold five people; a fifth room already houses five, so the card does not create a sixth place. The room_count {n: 4} predicate is the exact-count spelling (cf. A013/C123 'exactly 2 rooms'; '>=' is spelled {min} as in D087), and the ledger card_text states the resulting capacity, not rooms+1. Sources checked 2026-12-23: ledger card_text and BGA wiki ?p=3079 (same Japanese text); Unofficial Compendium v4.1 (English: 'Once you have 4 rooms, your house can hold 5 people'). Decision recorded in docs/rule-decisions.md (C010, Issue #2014; housing vocab U-1).",
        "tests": [
            case("C010-normal", {"rooms": 4, "major_improvements": 2},
                 {"play": "C010"}, {"housing_capacity": 5}),
            case("C010-not-triggered", {"rooms": 3, "major_improvements": 2},
                 {"play": "C010"}, {"housing_capacity": 3}),
            case("C010-five-rooms", {"rooms": 5, "major_improvements": 2},
                 {"play": "C010"}, {"housing_capacity": 5}),
        ],
    },
    "C011": {
        "post": "played_area",
        "effects": [
            effect("passive", [capacity(scope="card", animal_capacity=1, per_type=True)],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "The card holds up to 1 sheep, 1 wild boar and 1 cattle."
                 + HOLDING_REVIEW_NOTES
                 + " Play prerequisite 2 occupations added from the ledger/wiki.",
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("C011-normal", {"occupations": 1}, {"play": "C011"},
                 {"per_type_capacity": 1}),
            case("C011-one-per-species",
                 {"sheep": 1, "boar": 1, "cattle": 1},
                 {"place_animal": "sheep"},
                 {"place_rejected": True, "animal_capacity": 3},
                 notes="Up to 1 sheep, 1 wild boar and 1 cattle; a second sheep "
                       "is rejected by the species cap even though the total "
                       "capacity (3) is not full."),
            case("C011-species-overflow-returned-below-total-capacity",
                 {"sheep": 2}, {"enforce_capacity": True},
                 {"excess_returned": 1, "sheep_remaining": 1},
                 notes="A species above its individual cap is surplus even below "
                       "the total capacity: enforce_capacity returns the overflow "
                       "to the general supply."),
        ],
    },
    "A003": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [special("owner_choose_subset_then_draw_one", pool="occupation",
                            choose_count=3, when_fewer="use_all", draw_count=1,
                            then="may_play_without_occupation_fee")],
                   freq="once_per_play", dur="instant", decision="owner",
                   notes="Choose three held occupations and randomly draw one of them. You may play "
                         "the drawn occupation immediately without the occupation fee. Pass only "
                         "Paper Knife left. When fewer than three are held, the existing game "
                         "fallback considers all held occupations."),
        ],
        "notes": "The owner chooses the candidates and whether to play the drawn occupation. Only "
                 "Paper Knife passes left; printed non-tuition costs still apply.",
        "tests": [
            case("A003-normal", {"hand_occupations": 5},
                 {"play": "A003", "drawn_occupation_answer": "play"},
                 {"occupations_chosen_by_owner": 3, "randomly_drawn_from_chosen": 1,
                  "occupation_played": 1, "occupation_fee_paid": 0, "passed_left": ["A003"]}),
            case("A003-few-cards", {"hand_occupations": 2}, {"play": "A003"},
                 {"occupations_considered": 2, "randomly_drawn_from_chosen": 1}),
            case("A003-decline", {"hand_occupations": 5},
                 {"play": "A003", "drawn_occupation_answer": "decline"},
                 {"occupation_played": 0, "drawn_occupation_kept_in_hand": True,
                  "passed_left": ["A003"]}),
        ],
            },
            "C003": {
                "post": "left_neighbor_hand",
                "effects": [
                    effect("on_play",
                           [special("place_unplaced_person", amount=1, destination="work_phase", immediately=True)],
                           optional=True,
                           notes="When played during the work phase, the owner may immediately place another unplaced person (an immediate consecutive turn). If played outside the work phase, no extra placement occurs. Card passes to the left neighbor's hand."),
                ],
                "extra_references": [
                    {
                        "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                        "language": "en",
                        "checked_on": "2026-12-13",
                        "note": "Unofficial Compendium v4.1 C003 entry and Person's action / Turn definition",
                    },
                    {
                        "url": "http://playagricola.com/Agricola/Cards/index.php?id=1182",
                        "language": "en",
                        "checked_on": "2026-12-13",
                        "note": "PlayAgricola card DB noting Revised Edition work-phase restriction",
                    },
                ],
                "notes": "Cost: free. Prerequisite: must have at least 1 unplaced person after the current work placement consumes its person (wiki: 未配置の人物1), enforced by CardRequirement::HasUnplacedPerson before payment. Played in work phase: optionally place another unplaced person (2026-12-28 ruling: the English Revised 'can' is read as optional); card goes to left neighbour's hand. The immediate extra placement is wired through the post-play C003 offer and immediate_extra_worker_player. Verified via BGA Wiki (wiki_literature - complex card with unplaced-person prerequisite). Source: https://agricola.cloudfree.jp/?p=3086 (ja, 2026-11-16). 条件：未配置の人物1。コスト：なし。効果：労働フェイズ中に出したら、すぐに他の人物1人を配置する。左隣の手札へ移動。",
                "tests": [
                    case("C003-normal",
                         {"phase": "work", "unplaced_persons": 1, "persons": 3},
                         {"play": "C003"},
                         {"extra_person_placed": True, "unplaced_persons": 0}),
                    case("C003-no-unplaced-person",
                         {"phase": "work", "unplaced_persons": 0, "persons": 2},
                         {"play": "C003"},
                         {"playable": False},
                         scope="legal_play",
                         notes="Cannot be played if the player has no unplaced person remaining."),
                    case("C003-not-in-work-phase",
                         {"phase": "not_work", "unplaced_persons": 1},
                         {"play": "C003"},
                         {"extra_person_placed": False},
                         notes="Played outside the work phase the placement does not happen."),
                    case("C003-cost",
                         {"food": 0, "wood": 0, "clay": 0, "stone": 0, "reed": 0, "unplaced_persons": 1},
                         {"play": "C003"},
                         {"playable_without_resources": True},
                         notes="The card has no resource cost; it is playable with an empty stock when prerequisite is met."),
                    case("C003-pass-left",
                         {"hand_before": 1, "unplaced_persons": 1},
                         {"play": "C003"},
                         {"post_play": "left_neighbor_hand"}),
                ],
                "status": "bga_checked",
                "unresolved": [],
                "checked_on": "2026-12-13",
                "checked_by": "secondary source cross-reference (Compendium v4.1, PlayAgricola id=1182, BGA wiki)",
                "implementation_status": "implemented",
            },
            "C009": {
                "post": "left_neighbor_hand",
                "effects": [
                    effect("on_play",
                           [special("buy_animal",
                                   animal=["sheep", "boar", "cattle"],
                                   food_cost={"sheep": 0, "boar": 1, "cattle": 2},
                                   requires_capacity=True)],
                           optional=True, freq="once_per_play", dur="instant", snap="live_state",
                           notes="On play, if able to accommodate the animal, immediately buy 1 sheep/wild boar/cattle for 0/1/2 food.")
                ],
                "extra_references": [
                    {
                        "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                        "language": "en",
                        "checked_on": "2026-12-04",
                        "note": "Unofficial Compendium v4.1 C009 entry; 'immediately buy' is an on-play one-time purchase if able to accommodate",
                    },
                ],
                "notes": "Purchase window confirmed (Compendium v4.1): one-time immediate purchase on play using registered buy_animal vocabulary. See docs/rule-decisions.md.",
                "tests": [
                    case("C009-buy-sheep", {"animal_capacity": {"sheep": 1}, "food": 0}, {"buy_animal": "sheep"},
                         {"sheep_delta": 1, "food_delta": 0}),
                    case("C009-buy-boar", {"animal_capacity": {"boar": 1}, "food": 1}, {"buy_animal": "boar"},
                         {"boar_delta": 1, "food_delta": -1}),
                    case("C009-no-capacity", {"animal_capacity": {"sheep": 0}, "food": 5}, {"buy_animal": "sheep"},
                         {"sheep_delta": 0},
                         notes="Without capacity the animal cannot be bought."),
                    case("C009-no-food-boar", {"animal_capacity": {"boar": 1}, "food": 0}, {"buy_animal": "boar"},
                         {"boar_delta": 0, "food_delta": 0},
                         notes="1 food is required for a boar; 0 food blocks the purchase."),
                ],
                "status": "bga_checked",
                "unresolved": [],
            },
            "C018": {
                "post": "played_area",
                "effects": [
                    effect("anytime",
                           [special("discard_field_goods_plow_one", requires_cultivated_fields=3, fields_to_clear=1, plow_amount=1,
                                    window="anytime", frequency="unlimited", source_is_cultivated_field=True,
                                    plowed_field_any_empty_farmyard_space=True)],
                           cond=[cond("cultivated_fields_at_least", n=3)],
                           optional=True, freq="every_use", dur="permanent", snap="live_state", decision="owner",
                           notes="At any time while no PendingDecision is open (V10 anytime free action): with at least 3 cultivated fields, discard every good on one of those cultivated fields and plow 1 field.")
                ],
                "notes": "Cost: 2 wood. Printed points: 0. Implemented in src/cards/band_c.rs as CardEffect::Anytime (AnytimeActionKind::ClearFieldAndPlow, own-turn windows) and wired through the V10 free-action engine (legal_anytime_actions / apply_free): with 3+ planted fields, the owner discards the whole crop stack of one planted field and plows one adjacent empty farm space. Verified via BGA Wiki (https://agricola.cloudfree.jp/?p=3071). The any-time action during the harvest stays open (PR #681 review P1-3, Issue #714).",
                "tests": [
                    case("C018-normal", {"card_played": True, "cultivated_fields": 3, "field_goods": [{"field": 0, "good": "grain", "amount": 2}], "empty_spaces": 1},
                         {"free_action": "card_effect", "card_id": "C018", "discard_field": 0, "plow": 1},
                         {"fields_plowed": 1, "grain_removed": 2},
                         notes="With 3 cultivated fields, discard all goods on field 0 and plow 1 field."),
                    case("C018-boundary", {"card_played": True, "cultivated_fields": 2},
                         {"free_action": "card_effect", "card_id": "C018", "discard_field": 0, "plow": 1},
                         {"effect_allowed": False},
                         notes="With fewer than 3 cultivated fields the effect is rejected."),
                ],
                "status": "needs_resolution",
                "implementation_status": "tested",
                "unresolved": [
                    "timing: an any-time free action during the harvest is not expressible with the current window model (PR #681 review P1-3, Issue #714); the card is wired only for the own-turn windows (OwnTurnBeforeWork / OwnTurnAfterWork)",
                ],
            },
            "C020": {
                "post": "played_area",
                "effects": [
                    effect("after_worker_space",
                           [plow(1)],
                           cond=[cond("worker_space_used", spaces=["farmland", "cultivation"])],
                           optional=True,
                           freq="every_use",
                           dur="permanent",
                           decision="owner",
                           notes="Each time you use the Farmland or Cultivation action space, you may plow 1 additional field."),
                ],
                "extra_references": [
                    {
                        "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                        "language": "en",
                        "checked_on": "2026-12-13",
                        "note": "Unofficial Compendium v4.1 C020 entry confirming Round 9+ prerequisite and optional additional field plow on Farmland or Cultivation",
                    },
                ],
                "notes": "Cost: 3 wood + 1 food. Prerequisite: round_in [9..14] (established vocabulary, CardRequirement::RoundIn). Effect: each time you use Farmland or Cultivation, optionally plow 1 additional field (decision_owner: owner). Verified against Compendium v4.1 and BGA wiki (?p=3069); promoted to bga_checked. Live play is verified by tests/plow_field_foundation.rs and the Web cases in #1736: the round-nine gate and optional extra field on Farmland or Cultivation remain in place.",
                "tests": [
                    case("C020-normal",
                         {"empty_spaces": 3},
                         {"use_space": "farmland", "plow_extra": 1},
                         {"fields_delta": 1}),
                    case("C020-cultivation",
                         {"grain": 2, "fields_available": 2},
                         {"use_space": "cultivation", "plow_extra": 1},
                         {"fields_delta": 1}),
                    case("C020-declined",
                         {"empty_spaces": 3},
                         {"use_space": "farmland", "plow_extra": 0},
                         {"fields_delta": 0},
                         notes="Plowing the additional field is optional."),
                    case("C020-not-triggered",
                         {"empty_spaces": 3},
                         {"use_space": "forest"},
                         {"fields_delta": 0}),
                    case("C020-round8-rejected",
                         {"round": 8, "wood": 3, "food": 1},
                         {"play": "C020"},
                         {"playable": False},
                         scope="legal_play",
                         notes="Cannot be played before round 9."),
                    case("C020-round9-allowed",
                         {"round": 9, "wood": 3, "food": 1},
                         {"play": "C020"},
                         {"playable": True},
                         scope="legal_play",
                         notes="Playable in round 9 or later when cost is met."),
                ],
                "status": "bga_checked",
                "unresolved": [],
                "checked_on": "2026-12-13",
                "checked_by": "secondary source cross-reference (Compendium v4.1, BGA wiki)",
                "implementation_status": "tested",
            },
            "C054": {
                "post": "played_area",
                "effects": [
                    effect("after_field_phase",
                           [exchange(give=[{"good": "grain", "amount": 1}, {"good": "fence", "amount": 1}],
                                     receive=[{"good": "food", "amount": 5}])],
                           optional=True, freq="every_harvest", dur="permanent", snap="after_event",
                           notes="After the field phase of each harvest (wiki: 各収穫の畑フェイズの後), exchange 1 grain + 1 fence from your supply for 5 food. Implemented through SpendResourceTrigger::HarvestFieldPhase with SpendResourceOption::fence_cost.")
                ],
                "notes": "Cost: return 1 stable from supply (wiki: あなたのサプライの厩ひとつ), recorded as play.cost_expr return_stable. Printed points: 0. Effect: after each harvest's field phase (wiki: 各収穫の畑フェイズの後), optionally exchange 1 grain + 1 fence (from supply) for 5 food. Implemented in src/cards/per_card/c054.rs with SpendResourceTrigger::HarvestFieldPhase and fence_cost. Verified via BGA Wiki. Source: https://agricola.cloudfree.jp/?p=3035 (ja, 2026-11-16). 条件なし。コスト：自分のサプライの厩1。勝利点：0。効果：各収穫の畑フェイズの後、小麦1と柵1（両方とも自分のストックから）を食料5と交換できる。プレイエリアに残る。",
                "tests": [
                    case("C054-normal", {"grain": 2, "wood": 2, "food": 0}, {"run_harvest": True, "use_card": True},
                         {"food_delta": 5, "grain_delta": -1, "wood_delta": -1}),
                    case("C054-declined", {"grain": 2, "wood": 2, "food": 0}, {"run_harvest": True, "use_card": False},
                         {"food_delta": 0}),
                    case("C054-not-enough", {"grain": 0, "wood": 2}, {"run_harvest": True, "use_card": True},
                         {"food_delta": 0}),
                ],
                "status": "partial",
                "unresolved": [],
                "implementation_status": "tested",
            },
            "C056": {
                "checked_on": "2026-12-14",
                "extra_references": [
                    {
                        "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                        "language": "en",
                        "checked_on": "2026-12-14",
                        "note": "Agricola (Revised Edition) Unofficial Compendium v4.1; confirms 1 food per new stable (3 food instead for last stable) and 1 clay instead of 2 wood for 1 stable per build",
                    },
                    {
                        "url": "https://ms.boardgamearena.com/forum/viewtopic.php?t=27818",
                        "language": "en",
                        "checked_on": "2026-12-14",
                        "note": "BGA forum corroborating card text ('1 clay instead of 2 wood') and interaction with Groom (B089)",
                    },
                    {
                        "url": "https://forum.boardgamearena.com/viewtopic.php?t=50603",
                        "language": "en",
                        "checked_on": "2026-12-14",
                        "note": "BGA forum user report (unconfirmed by developer) noting BGA triggers 3 food only on the 4th stable even if 1 stable was returned via C054 Market Stall",
                    },
                ],
                "post": "played_area",
                "effects": [
                    effect("after_stable_built",
                           [gain("food", 1)],
                           optional=False, freq="every_use", dur="permanent", snap="after_event",
                           notes="For each newly built stable gain 1 food; for your last one gain 3 food instead (provisional: encoded as +1 per build with the final-build 3-food replacement left to the V02 predicate flagged in unresolved)."),
                    effect("passive",
                           [special("build_stable_alternate_cost", pay_good="clay", pay_amount=1, once_per_build=True)],
                           optional=False, freq="always", dur="permanent", snap="live_state", order=1,
                           notes="Each time you build stables you may build exactly 1 of them for 1 clay instead of 2 wood.")
                ],
                "notes": "解釈確定（Compendium v4.1 / BGA Wiki ?p=3033 / BGA Forum t=27818）: コスト木1・印刷点0・前提なし。厩を新規建設するたび食料1（最後の厩なら代わりに食料3）、また厩建設アクションごとにちょうど1棟まで木材2の代わりにレンガ1で建設できる（旧spec/testの木材1誤記を修正）。残課題は V02（stable_ordinal_built / is_last_stable 述語および C054 露店併用時の「最後の厩」判定：4棟目固定か残サプライ0か、BGAフォーラム t=50603 は開発者未確認）と V04（build_stable_alternate_cost のエンジン支払選択配線）。",
                "tests": [
                    case("C056-normal", {"food": 0, "stables": 1}, {"build_stables": 1},
                         {"food_delta": 1, "stables_delta": 1}),
                    case("C056-clay-build", {"clay": 1, "wood": 0, "stables": 0, "food": 0}, {"build_stables": 1, "pay": "clay"},
                         {"stables_delta": 1, "clay_delta": -1, "food_delta": 1},
                         notes="Building 1 stable using 1 clay instead of 2 wood also grants 1 food."),
                    case("C056-clay-limited", {"clay": 3, "wood": 3, "stables": 0, "food": 0}, {"build_stables": 2, "pay": "clay"},
                         {"stables_delta": 2, "clay_delta": -1, "wood_delta": -2, "food_delta": 2},
                         notes="Exactly 1 stable per build action may use 1 clay instead of 2 wood; the second stable still costs 2 wood."),
                    case("C056-timing-pending", {"stables": 3, "stables_in_supply": 1}, {"build_stables": 1},
                         {"review_status": "needs_resolution"},
                         notes="Fail-closed: building the 4th/last stable should grant 3 food instead of 1, but stable_ordinal_built/is_last_stable predicate and C054 supply-return edge case remain unresolved."),
                ],
                "status": "needs_resolution",
                "unresolved": [
                    "effects[0] (V02 remaining): stable_ordinal_built / is_last_stable predicate is not yet in active vocabulary/engine, and C054 Market Stall edge case (4th stable on farmyard vs 0 left in supply; BGA forum t=50603 unconfirmed by dev) remains open",
                    "effects[1] (V04 remaining): build_stable_alternate_cost (1 clay instead of 2 wood, once per build) engine payment-choice wiring is pending"
                ],
            },
            "C057": {
                "post": "played_area",
                "effects": [
                    effect("on_play",
                           [exchange(give=[{"good": "food", "amount": 3}],
                                     receive=[{"good": "vegetable", "amount": 1}])],
                           optional=True, freq="once_per_play", dur="instant", decision="owner",
                           notes="On play: may immediately buy 1 vegetable for 3 food."),
                    effect("anytime",
                           [exchange(give=[{"good": "vegetable", "amount": 1}],
                                     receive=[{"good": "food", "amount": 4}],
                                     take_top_of_stack=True, window="anytime",
                                     frequency="unlimited")],
                           cond=[cond("field_vegetable_stacked", min_stack=2)],
                           optional=True, freq="every_use", dur="permanent", snap="live_state", order=1,
                           decision="owner",
                           notes="At any time while no PendingDecision is open (V10 anytime free action): discard the top vegetable of a field stack of 2+ vegetables to gain 4 food.")
                ],
                "notes": "Cost: free. Printed points: 0. Effect 1 (on play): optionally buy 1 vegetable for 3 food. Effect 2 (any-time free action): discard the top vegetable of a field stack of 2+ vegetables for 4 food. Verified via BGA Wiki (https://agricola.cloudfree.jp/?p=3032). The any-time window boundary and the engine implementation stay open (PR #681 review P1-3/P2-2, Issue #714).",
                "tests": [
                    case("C057-buy", {"food": 3, "vegetable": 0}, {"play": "C057", "buy": True},
                         {"food_delta": -3, "vegetable_delta": 1}),
                    case("C057-decline-buy", {"food": 3, "vegetable": 0}, {"play": "C057", "buy": False},
                         {"food_delta": 0, "vegetable_delta": 0}),
                    case("C057-cook", {"stacked_vegetables": 2, "food": 0},
                         {"free_action": "card_effect", "card_id": "C057", "op": "convert_top_vegetable"},
                         {"food_delta": 4, "stacked_vegetables": 1},
                         notes="Any-time free action: discard the top vegetable of a stack of 2+ for 4 food."),
                ],
                "status": "needs_resolution",
                "implementation_status": "tested",
                "unresolved": [
                    "timing: the on-play vegetable purchase and the any-time food conversion cannot be chained inside one play resolution (the free action is closed while a PendingDecision is open) and the any-time action during the harvest is not expressible (PR #681 review P1-3, Issue #714)",
                    "engine: the V10 anytime free-action window and the B5 V05/V10 turn-flow foundation are not merged into the engine; only the spec contract is recorded here (PR #681 review P1-2/P1-3, Issue #714)",
                ],
            },
            "A004": {
        "post": "left_neighbor_hand",
        # Printed text (ledger card_text): gain 1 wood per room immediately;
        # only the +1 extra is gated on rooms > people. The previous single
        # effect put `rooms_exceed_people` on BOTH steps, which contradicted
        # the printed text, the notes, and the A004-no-bonus contract.
        "effects": [
            effect("on_play", [gain("wood", per(count("room"), 1))], order=1),
            effect("on_play", [gain("wood", 1)],
                   cond=[cond("rooms_exceed_people")], order=2),
        ],
        "notes": "Gain 1 wood per room; if rooms exceed people, gain 1 extra wood; pass left.",
        "implementation_status": "tested",
        "tests": [
            case("A004-normal", {"rooms": 3, "people": 2}, {"play": "A004"},
                 {"wood_delta": 4}),
            case("A004-no-bonus", {"rooms": 2, "people": 3}, {"play": "A004"},
                 {"wood_delta": 2}),
            case("A004-boundary", {"rooms": 2, "people": 2}, {"play": "A004"},
                 {"wood_delta": 2}, "effect_only",
                 "rooms == people is not rooms_exceed_people; the per-room base still applies without the extra wood."),
            case("A004-cost-food", {"rooms": 2, "people": 2, "food": 2, "grain": 0},
                 {"play": "A004", "cost_option": 0},
                 {"food_delta": -2, "wood_delta": 2}, "legal_play",
                 "Alternative cost option 0 pays exactly 2 food before the on-play wood gain."),
            case("A004-cost-grain", {"rooms": 2, "people": 2, "food": 0, "grain": 1},
                 {"play": "A004", "cost_option": 1},
                 {"grain_delta": -1, "wood_delta": 2}, "legal_play",
                 "Alternative cost option 1 pays exactly 1 grain before the on-play wood gain."),
            case("A004-cost-insufficient-food", {"rooms": 2, "people": 2, "food": 1, "grain": 0},
                 {"play": "A004", "cost_option": 0},
                 {"play_rejected": True, "wood_delta": 0}, "legal_play",
                 "Only 1 food in stock: the 2-food option cannot be paid and the play fails closed with no wood gain."),
            case("A004-cost-insufficient-grain", {"rooms": 2, "people": 2, "food": 0, "grain": 0},
                 {"play": "A004", "cost_option": 1},
                 {"play_rejected": True, "wood_delta": 0}, "legal_play",
                 "No grain in stock: the grain option cannot be paid and the play fails closed."),
        ],
        "status": "needs_resolution",
        "unresolved": [
            "play.cost: the wiki shows only alternative costs (2 food / 1 grain); the base resource cost is not stated"
        ],
    },
    "A009": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play",
                   [exchange(give=[{"good": "sheep", "amount": 1}],
                             receive=[{"good": "cattle", "amount": 1}])],
                   cond=[cond("animal_count_at_least", animal="sheep", n=1)],
                   freq="once_per_play"),
        ],
        "notes": "On play, exchange exactly 1 sheep for 1 cattle, then pass the card left; the sheep is the exchange input, not a second independent play cost.",
        "tests": [
            case("A009-normal", {"sheep": 1}, {"play": "A009"},
                 {"sheep_delta": -1, "cattle_delta": 1,
                  "post_play": "left_neighbor_hand"},
                 notes="The exchange resolves immediately on play, before the card is passed left."),
            case("A009-not-triggered", {"sheep": 0},
                 {"kind": "resolve_on_play_effect", "card_id": "A009"},
                 {"sheep_delta": 0, "cattle_delta": 0, "effect_triggered": False},
                 notes="Without a sheep the exchange condition is unmet; a legal play also requires at least one sheep."),
            case("A009-scope-boundary", {
                "players": 2, "owner": 0, "owner_sheep": 1, "owner_cattle": 0,
                "left_neighbor_sheep": 1, "left_neighbor_cattle": 0,
            }, {"play": "A009"}, {
                "owner_sheep_delta": -1, "owner_cattle_delta": 1,
                "left_neighbor_sheep_delta": 0, "left_neighbor_cattle_delta": 0,
                "post_play": "left_neighbor_hand",
            }, notes="The exchange targets only the owner; the left neighbor receives the card, not the owner's animals."),
            case("A009-exchange-cost-boundary", {"sheep": 2}, {"play": "A009"},
                 {"sheep_delta": -1, "sheep_remaining": 1,
                  "cattle_delta": 1, "exchange_count": 1},
                 notes="Exactly one sheep is consumed in the printed sheep-for-cattle exchange; no separate second sheep is paid."),
            case("A009-not-before-play", {
                "sheep": 1,
                "card_location": {"card_id": "A009", "player": 0, "zone": "hand"},
            }, {"kind": "observe_before_play", "card_id": "A009"}, {
                "sheep_delta": 0, "cattle_delta": 0,
                "card_location": {"card_id": "A009", "player": 0, "zone": "hand"},
            }, notes="The on-play exchange does not occur while A009 is still only in hand."),
            case("A009-no-repeat-after-transfer", {
                "players": 2, "owner": 0, "owner_sheep": 0, "owner_cattle": 1,
                "recipient_sheep": 1, "recipient_cattle": 0,
                "card_location": {"card_id": "A009", "player": 1, "zone": "hand"},
            }, {"kind": "observe_after_transfer", "card_id": "A009"}, {
                "owner_sheep_delta": 0, "owner_cattle_delta": 0,
                "recipient_sheep_delta": 0, "recipient_cattle_delta": 0,
                "card_location": {"card_id": "A009", "player": 1, "zone": "hand"},
            }, notes="After the original owner's exchange and leftward transfer, merely holding A009 does not trigger the effect again; it waits for a later play."),
            case("A009-insufficient-sheep-illegal", {"sheep": 0}, {"play": "A009"},
                 {"play_allowed": False, "sheep_delta": 0, "cattle_delta": 0}, scope="legal_play",
                 notes="A009 cannot be legally played without the sheep required by its exchange."),
        ],
        "status": "needs_resolution",
        "unresolved": [
            "play.cost: the base resource cost is not stated; the printed text identifies 1 sheep as the exchange input, not as a second independent play cost"
        ],
    },
    "A010": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("passive", [capacity(scope="card", person_capacity=1)],
                   freq="always", dur="permanent", snap="live_state"),
            effect("passive", [special("forbid_renovation")],
                   freq="always", dur="permanent", snap="live_state", order=1),
            effect("passive", [special("play_via_major_improvement_only")],
                   freq="always", dur="permanent", snap="live_state", order=2),
        ],
        "notes": ("Playable only via a Major Improvement action; houses 1 person; may no longer "
                  "renovate. Implementation (Issue #2344): CardEffect::Prerequisite"
                  "{PlayViaMajorImprovementOnly} + CardEffect::Prerequisite{HouseIs(Wood)} "
                  "(printed まだ木の家 from the base ledger, the U-9 spec gap) + "
                  "Passive{CardHousingLatch} + Passive{ForbidRenovation} in src/cards/band_a.rs; "
                  "the play-channel restriction is enforced at the play dispatcher's Replace "
                  "phase (played_on_space), card-granted improvement actions stay allowed."),
        "tests": [
            case("A010-normal", {"family": 2, "rooms": 2}, {"play": "A010"},
                 {"housing_capacity": 3}),
            case("A010-renovation", {"renovations_left": 1}, {"play": "A010", "renovate": True},
                 {"renovation_allowed": False}),
            case("A010-wrong-action", {"action": "minor_improvement"}, {"play": "A010"},
                 {"play_rejected": True}),
        ],
    },
    "A014": {
        "implementation_status": "in_progress",
        "post": "played_area",
        "effects": [
            effect("passive",
                   [discount_cost(good="reed", amount=2, scope="room_building"),
                    discount_cost(good=table("house", {"wood": "wood", "clay": "clay",
                                                       "stone": "stone"}),
                                  amount=table("house", {"wood": 2, "clay": 3, "stone": 4}),
                                  scope="room_building")],
                   cond=[cond("rooms_built_at_once_at_least", n=2)],
                   freq="every_use", dur="permanent", snap="before_event"),
        ],
        "notes": "Reduce the total payment before building at least two rooms together: two reed and, according to the house material, two wood, three clay, or four stone. Once per action, not a rebate.",
        "tests": [
            case("A014-normal", {"rooms_built": 2, "house": "wood"}, {"build_rooms": 2},
                 {"reed_discount": 2, "wood_discount": 2}),
            case("A014-stone", {"rooms_built": 2, "house": "stone"}, {"build_rooms": 2},
                 {"stone_discount": 4}),
            case("A014-not-triggered", {"rooms_built": 1}, {"build_rooms": 1},
                 {"reed_discount": 0}),
        ],
    },
    "A015": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [stable(1, wood_cost=1)],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"]),
                         cond("resource_at_least", good="wood", n=7)],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After a wood accumulation space with at least 7 wood in supply: build 1 stable for 1 wood.",
        "tests": [
            case("A015-normal", {"wood": 7}, {"use_space": "forest", "build": 1},
                 {"stables_delta": 1, "wood_delta": -1}),
            case("A015-not-triggered", {"wood": 6}, {"use_space": "forest", "build": 1},
                 {"stables_delta": 0}),
        ],
    },
    "A018": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [plow(2)],
                   cond=[cond("worker_space_used", spaces=["farmland", "cultivation"]),
                         cond("first_person_of_round")],
                   optional=True, freq="once_per_game", dur="permanent", decision="owner"),
        ],
        "notes": "Once: using Farmland or Cultivation with the first person placed in a round plows 2 extra fields.",
        "tests": [
            case("A018-normal", {"used_before": False}, {"use_space": "farmland"},
                 {"fields_delta": 2}),
            case("A018-once", {"used_before": True}, {"use_space": "farmland"},
                 {"fields_delta": 0}),
        ],
    },
    "A019": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A019 entry: At the start of that round, you can plow the field (optional).",
            },
        ],
        "effects": [
            effect("on_play", [special("place_on_round_spaces", marker_kind="field_tile", rounds=5)]),
            effect("round_start", [choice(
                       options=[
                           {
                               "action": "plow_reserved_field",
                               "effect": {
                                   "operation": "exchange",
                                   "params": {
                                       "receive": {
                                           "operation": "plow_field",
                                           "params": {"amount": 1},
                                       },
                                   },
                               },
                           },
                           {"action": "decline", "effect": None},
                       ],
                       consume_marker=True,
                   )],
                   cond=[cond("round_space_has_marker", kind="field_tile")],
                   optional=True, freq="every_round", dur="permanent", order=1, decision="owner",
                   notes="At the start of the marked round the owner may plow the reserved tile onto a legal farm cell (free, D091 鋤手's plow_reserved_field shape without the food cost) or decline; the marker is consumed either way and no later round re-asks."),
        ],
        "notes": "Place 1 field tile on the round 5 rounds ahead; at its start, the owner chooses a legal farm cell to plow (free) or declines, and the reservation is consumed exactly once in every case.",
        "implementation_status": "tested",
        "tests": [
            case("A019-normal", {"round": 3}, {"play": "A019"}, {"marked_round": 8}),
            case("A019-round", {"current_round": 8, "marker": True}, {"start_round": 8},
                 {"field_tile_taken": True}),
            case("A019-round-choice", {"current_round": 6, "marker": True},
                 {"start_round": 6, "choose": "plow_reserved_field", "cell": 2},
                 {"plowed_cell": 2, "marker_consumed": True, "retrigger": False},
                 scope="integration",
                 notes="Issue #2723: the owner picks a legal farm cell (free); the reservation is consumed once."),
            case("A019-round-decline", {"current_round": 6, "marker": True},
                 {"start_round": 6, "choose": "decline"},
                 {"plowed_cells": 0, "marker_consumed": True, "retrigger": False},
                 scope="integration",
                 notes="Issue #2723: declining places nothing and still consumes the reservation once."),
            case("A019-round-no-legal", {"current_round": 6, "marker": True, "farm": "full"},
                 {"start_round": 6},
                 {"plowed_cells": 0, "marker_consumed": True, "retrigger": False},
                 scope="integration",
                 notes="Issue #2723: with no legal cell the reservation is consumed without an error and never re-asked."),
        ],
    },
    "A020": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [effect("on_play", [plow(2, max=True)])],
        "tests": [
            case("A020-normal", {"empty_farmyard": 3}, {"play": "A020", "plow": 2},
                 {"fields_delta": 2}),
            case("A020-boundary", {"empty_farmyard": 1}, {"play": "A020", "plow": 1},
                 {"fields_delta": 1}),
            case("A020-r1-missing-grain", {"round": 1, "grain": 0, "food": 1}, {"play": "A020"},
                 {"play_legal": False, "grain_delta": 0, "food_delta": 0}, scope="legal_play"),
            case("A020-r3-grain-only", {"round": 3, "grain": 1, "food": 1}, {"play": "A020"},
                 {"play_legal": True, "grain_delta": -1, "food_delta": 0}, scope="legal_play"),
            case("A020-r4-missing-food", {"round": 4, "grain": 1, "food": 0}, {"play": "A020"},
                 {"play_legal": False, "grain_delta": 0, "food_delta": 0}, scope="legal_play"),
            case("A020-r4-surcharge", {"round": 4, "grain": 1, "food": 1}, {"play": "A020"},
                 {"play_legal": True, "grain_delta": -1, "food_delta": -1}, scope="legal_play"),
            case("A020-r5-last-round", {"round": 5, "grain": 1, "food": 1}, {"play": "A020"},
                 {"play_legal": True, "grain_delta": -1, "food_delta": -1}, scope="legal_play"),
            case("A020-r6-too-late", {"round": 6, "grain": 1, "food": 1}, {"play": "A020"},
                 {"play_legal": False, "grain_delta": 0, "food_delta": 0}, scope="legal_play"),
        ],
    },
    "A022": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("mark_round_space", offset="per_fence_in_supply")]),
            effect("round_start", [special("grant_extra_person")],
                   cond=[cond("round_space_has_marker", kind="person_marker")],
                   freq="every_round", dur="permanent", order=1),
        ],
        "notes": "Mark the round (current + fences in supply); in that round only, place 1 extra person.",
        "tests": [
            case("A022-normal", {"round": 4, "fences_in_supply": 2}, {"play": "A022"},
                 {"marked_round": 6, "extra_person_round": 6}),
            case("A022-round", {"current_round": 6, "marker": True}, {"start_round": 6},
                 {"extra_person_granted": True}),
        ],
    },
    "A023": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [action("major_or_minor_improvement", must_spend_stone=True)],
                   cond=[cond("worker_space_used", spaces=["western_quarry", "eastern_quarry"])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "After using either Western or Eastern Quarry, the owner receives a Major or Minor Improvement action. The chosen market major or hand minor must have an effective payable cost that spends at least 1 stone.",
        "tests": [
            case("A023-normal", {"stone": 1}, {"use_space": "western_quarry"},
                 {"improvement_action_granted": True, "stone_required": 1}),
            case("A023-minor-stone-cost", {"stone": 1, "minor_in_hand": "A023_TEST_STONE_MINOR"},
                 {"use_space": "eastern_quarry"},
                 {"improvement_action_granted": True, "minor_candidate_offered": True},
                 notes="The Major or Minor Improvement grant includes an affordable hand minor whose effective cost spends at least 1 stone."),
            case("A023-not-triggered", {"stone": 1}, {"use_space": "forest"},
                 {"improvement_action_granted": False}),
        ],
    },
    "A025": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("use_first_space_of_work_phase",
                                       single_occupant_only=True)],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "Each work phase: may use the first non-accumulating space used by any player while it holds exactly 1 person.",
        "implementation_status": "implemented",
        "tests": [
            case("A025-normal", {"first_space": "farmland", "occupants": 1},
                 {"use_space": "farmland"}, {"action_allowed": True}),
            case("A025-crowded", {"first_space": "farmland", "occupants": 2},
                 {"use_space": "farmland"}, {"action_allowed": False}),
        ],
    },
    "A028": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("passive", [special("ignore_occupation", space="lessons")],
                   freq="always", dur="permanent", snap="live_state"),
            effect("passive", [special("substitute_cost", material_from="food",
                                       material_to="wood", scope="occupation_cost")],
                   freq="always", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "Lessons count as unoccupied; each occupation cost food may be replaced with wood.",
        "tests": [
            case("A028-normal", {"space_occupied": True}, {"use_space": "lessons"},
                 {"action_allowed": True},
                 notes="With Forest School already in play, an occupied Lessons space is treated as available."),
            case("A028-lessons-unoccupied", {"space_occupied": False},
                 {"use_space": "lessons"}, {"action_allowed": True},
                 notes="Boundary case: the card does not make an otherwise open Lessons space unavailable."),
            case("A028-other-occupied-space", {"space_occupied": True},
                 {"use_space": "forest"}, {"action_allowed": False},
                 notes="The ignore-occupation permission is limited to Lessons; it does not bypass occupation on another space."),
            case("A028-not-played", {"card_in_play": False, "space_occupied": True},
                 {"use_space": "lessons"}, {"action_allowed": False},
                 notes="Before the passive card effect is active, an occupied Lessons space remains unavailable."),
            case("A028-substitute", {"occupation_cost": {"food": 2}, "food": 0, "wood": 2},
                 {"play_occupation": "A086"}, {"food_spent": 0, "wood_spent": 2},
                 notes="A028 lets wood replace occupation food one-for-one; exactly enough wood pays the full two-food fee."),
            case("A028-substitute-boundary", {"occupation_cost": {"food": 2}, "food": 1, "wood": 1},
                 {"play_occupation": "A086"}, {"food_spent": 1, "wood_spent": 1},
                 notes="Mixed payment at the resource boundary: one wood substitutes for one food and the remaining food is paid normally."),
            case("A028-substitute-insufficient-resources", {"occupation_cost": {"food": 2}, "food": 0, "wood": 1},
                 {"play_occupation": "A086"},
                 {"play_rejected": True, "food_spent": 0, "wood_spent": 0},
                 notes="The substitution does not waive any part of the fee: with no food and only one of the two required wood, payment fails without partial spending."),
            case("A028-not-occupation-cost", {"food": 0, "wood": 2},
                 {"pay_improvement_cost": {"food": 2}},
                 {"payment_allowed": False, "food_spent": 0, "wood_spent": 0},
                 notes="The food-to-wood substitution applies only to occupation costs, not other costs."),
            case("A028-cost-before-play", {"card_in_play": False, "occupation_cost": {"food": 1}, "food": 0, "wood": 1},
                 {"play_occupation": "A086"}, {"play_rejected": True, "wood_spent": 0},
                 notes="The permanent substitution starts only after Forest School is played; it cannot fund an earlier occupation."),
            case("A028-cost-after-play", {"card_in_play": True, "occupation_cost": {"food": 2}, "food": 0, "wood": 2},
                 {"play_occupation": "A086"}, {"food_spent": 0, "wood_spent": 2},
                 notes="After Forest School has entered play, its passive substitution is available at the occupation payment timing."),
        ],
    },
    "A031": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("end_scoring",
                   [points({"op": "min",
                            "args": [{"op": "count", "args": ["major_improvement"]},
                                     {"op": "count", "args": ["unused_farmyard_space"]}]})],
                   freq="end_of_game", dur="permanent", snap="live_state"),
        ],
        "notes": "At scoring: 1 point per major improvement, capped at the number of unused farmyard spaces.",
        "tests": [
            case("A031-normal", {"major_improvements": 3, "unused_farmyard_spaces": 5},
                 {"end_scoring": True}, {"points_delta": 3}),
            case("A031-capped", {"major_improvements": 5, "unused_farmyard_spaces": 2},
                 {"end_scoring": True}, {"points_delta": 2}),
            case("A031-not-triggered",
                 {"major_improvements": 3, "unused_farmyard_spaces": 5, "card_played": False},
                 {"end_scoring": True}, {"points_delta": 0},
                 notes="Without A031 in the played area the same farm scores no bonus."),
            case("A031-boundary-equal",
                 {"major_improvements": 2, "unused_farmyard_spaces": 2},
                 {"end_scoring": True}, {"points_delta": 2},
                 notes="Equal counts are not capped: the whole major-improvement count scores."),
            case("A031-zero-unused",
                 {"major_improvements": 3, "unused_farmyard_spaces": 0},
                 {"end_scoring": True}, {"points_delta": 0}),
            case("A031-play-cost",
                 {"food": 3, "card_in_hand": "A031"},
                 {"play": "A031", "via": "meeting_place"},
                 {"play_allowed": True, "food_delta": -2, "printed_points": 0,
                  "post_play": "played_area"},
                 scope="legal_play"),
            case("A031-live-state",
                 {"major_improvements": 2, "unused_farmyard_spaces": 4,
                  "unused_farmyard_spaces_at_scoring": 1},
                 {"end_scoring": True}, {"points_delta": 1},
                 scope="integration",
                 notes="The bonus uses the state at scoring time, not the state when played."),
        ],
    },
    "A034": {
        "post": "played_area",
        "effects": [
            effect("after_fence_build",
                   [exchange(give=[{"good": "wood", "amount": 1},
                                   {"good": "fence", "amount": 1}],
                             receive=[{"good": "food", "amount": 2},
                                      {"good": "points", "amount": 1}])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After building fences: may exchange 1 wood and 1 stock (unbuilt) fence for 2 food and 1 point. The fence payment is booked on the shared fences_paid ledger, so the usable 15-segment budget drops to 14 (human decision 2026-11-30). The printed 職業2 prerequisite is modelled as occupation_count: 2. Implemented as CardEffect::AfterFenceBuildExchange in src/cards/band_a.rs; contract scenarios in tests/card_scenarios/band_a.rs.",
        "implementation_status": "implemented",
        "tests": [
            case("A034-normal", {"wood": 1, "fences_in_supply": 1},
                 {"build_fences": 1, "exchange": True},
                 {"wood_delta": -1, "food_delta": 2, "points_delta": 1}),
            case("A034-declined", {"wood": 1}, {"build_fences": 1, "exchange": False},
                 {"wood_delta": 0}),
        ],
    },
    "A035": {
        "post": "played_area",
        "effects": [
            effect("round_end", [points(per(count("newborn_returned_from_fishing"), 2))],
                   cond=[cond("person_returned_from_fishing")],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "Returning-home phase: 2 points per newborn returned from the Fishing space. Implemented as CardEffect::ReturningHomeGainPointsPerNewbornFromSpace in src/cards/band_a.rs on the placement.newborn@1 attribution; contract tests in tests/a035_swimming_class.rs.",
        "implementation_status": "tested",
        "tests": [
            case("A035-normal", {"newborns_on_fishing": 2}, {"run_round": True},
                 {"points_delta": 4}),
            case("A035-not-triggered", {"newborns_on_fishing": 0}, {"run_round": True},
                 {"points_delta": 0}),
        ],
    },
    "A036": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [exchange(give=[{"good": "food",
                                    "amount": {"op": "min",
                                               "args": [{"op": "resource_count",
                                                         "args": ["food"]},
                                                        {"op": "count",
                                                         "args": ["completed_harvest"]}]}}],
                             receive=[{"good": "points",
                                       "amount": {"op": "min",
                                                  "args": [{"op": "resource_count",
                                                            "args": ["food"]},
                                                           {"op": "count",
                                                            "args": ["completed_harvest"]}]}}])],
                   optional=True, decision="owner"),
        ],
        "notes": "Exchange any number of food for points, capped at the number of completed harvests. Implemented as CardEffect::OnPlayExchange (give Food, receive Points, optional) in src/cards/presets.rs verified_exchange_cards(); the completed-harvest cap is derived from DispatchContext.round + model::HARVEST_ROUNDS in card_events::handle_on_play_exchange — no new saved field. Dispatcher contract tests: tests/ch06_onplay_exchange.rs (A036-normal / A036-capped).",
        "implementation_status": "implemented",
        "tests": [
            case("A036-normal", {"food": 3, "completed_harvests": 5}, {"exchange": 3},
                 {"food_delta": -3, "points_delta": 3}),
            case("A036-capped", {"food": 3, "completed_harvests": 2}, {"exchange": 3},
                 {"food_delta": -2, "points_delta": 2}),
            case("A036-timing-before-first-harvest",
                 {"food": 3, "round": 4}, {"exchange": 3},
                 {"food_delta": 0, "points_delta": 0},
                 notes="Round 4's harvest has not ended yet, so the cap is 0."),
            case("A036-timing-after-first-harvest",
                 {"food": 3, "round": 5}, {"exchange": 3},
                 {"food_delta": -1, "points_delta": 1},
                 notes="The finished round-4 harvest opens exactly one exchange unit."),
            case("A036-boundary-equal",
                 {"food": 2, "completed_harvests": 2}, {"exchange": 2},
                 {"food_delta": -2, "points_delta": 2},
                 notes="food == completed harvests: the cap is inclusive, nothing remains."),
            case("A036-boundary-cap-plus-one",
                 {"food": 5, "completed_harvests": 4}, {"exchange": 4},
                 {"food_delta": -4, "points_delta": 4},
                 notes="One food above the cap stays in the supply."),
            case("A036-declined",
                 {"food": 0, "completed_harvests": 5}, {"exchange": 0},
                 {"food_delta": 0, "points_delta": 0},
                 notes="No food to spend: the optional exchange does not fire."),
            case("A036-owner-only",
                 {"food": 3, "neighbor_food": 4, "completed_harvests": 2}, {"exchange": 2},
                 {"food_delta": -2, "points_delta": 2,
                  "neighbor_food_delta": 0, "neighbor_points_delta": 0},
                 notes="The exchange targets the owner only."),
            case("A036-play-cost",
                 {"clay": 2, "card_in_hand": "A036"},
                 {"play": "A036", "via": "meeting_place"},
                 {"play_allowed": True, "clay_delta": -2, "printed_points": 0,
                  "post_play": "played_area"},
                 scope="legal_play"),
        ],
    },
    "A037": {
        "post": "played_area",
        "effects": [
            effect("after_renovation",
                   [spend("wood", 1), gain("grain", 1), points(1)],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Each renovation: may pay 1 wood for 1 point and 1 grain.",
        "tests": [
            case("A037-normal", {"wood": 1}, {"renovate": 1, "use_card": True},
                 {"wood_delta": -1, "grain_delta": 1, "points_delta": 1}),
            case("A037-declined", {"wood": 1}, {"renovate": 1, "use_card": False},
                 {"wood_delta": 0}),
        ],
    },
    "A039": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [gain("grain", 1, target="owner"), points(3)],
                   cond=[cond("worker_space_used", space="this_card"),
                         cond("other_player_only")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Shared action space: users gain 3 points; other players must first pay the owner 1 grain.",
        "tests": [
            case("A039-normal", {"points": 0}, {"other_player_uses": "this_card"},
                 {"points_delta": 3, "owner_grain_delta": 1}),
            case("A039-owner", {"points": 0}, {"owner_uses": "this_card"},
                 {"points_delta": 3, "owner_grain_delta": 0}),
        ],
    },
    "A040": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_clay_on_unused_farmyard")]),
            effect("after_farmyard_space_used",
                   [special("take_clay_from_space"),
                    exchange(give=[{"good": "clay", "amount": 1}],
                             receive=[{"good": "food", "amount": 2}])],
                   optional=True, freq="every_use", dur="permanent", order=1,
                   decision="owner"),
        ],
        "notes": "Place 1 clay on each unused farmyard space; when a space is used, take the clay and may exchange it for 2 food.",
        "tests": [
            case("A040-normal", {"unused_farmyard_spaces": 4}, {"play": "A040"},
                 {"spaces_with_clay": 4}),
            case("A040-take", {"spaces_with_clay": 2}, {"use_farmyard_space": True},
                 {"clay_delta": 1, "food_delta": 2}),
        ],
    },
    "A042": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [gain("wood", 1)],
                   cond=[cond("worker_space_used", space="fishing")],
                   freq="every_use", dur="permanent"),
            effect("after_worker_space", [gain("food", 1)],
                   cond=[cond("worker_space_used", space="forest")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "Fishing gives 1 extra wood; Forest gives 1 extra food; Copse and Grove do not.",
        "tests": [
            case("A042-fishing", {"wood": 0}, {"use_space": "fishing"},
                 {"wood_delta": 1}),
            case("A042-forest", {"food": 0}, {"use_space": "forest"},
                 {"food_delta": 1}),
            case("A042-copse-not-triggered", {"food": 0}, {"use_space": "copse"},
                 {"food_delta": 0}),
            case("A042-grove-not-triggered", {"food": 0}, {"use_space": "grove"},
                 {"food_delta": 0}),
            case("A042-not-triggered", {"wood": 0}, {"use_space": "clay_pit"},
                 {"wood_delta": 0}),
        ],
    },
    "A043": {
        "post": "played_area",
        "effects": [
            effect("after_stable_built",
                   [special("place_on_round_spaces", good="food", amount=1, rounds=3)],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Whenever the owner builds at least 1 stable during their own turn, place 1 food on each of the next 3 round spaces; collect each food at the start of its round. Several stables built in one action trigger only once.",
        "implementation_status": "implemented",
        "tests": [
            case("A043-normal", {"stables_built": 1}, {"end_turn": True},
                 {"rounds_with_food": 3}),
            case("A043-not-triggered", {"stables_built": 0}, {"end_turn": True},
                 {"rounds_with_food": 0}),
        ],
    },
    "A044": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_on_round_spaces", good="food", amount=1, rounds=3)]),
        ],
        "notes": "Place 1 food on each of the next 3 round spaces.",
        "implementation_status": "in_progress",
        "tests": [
            case("A044-exactly-two", {"occupations": 2, "wood": 1}, {"play": "A044"}, {"can_play": True}, scope="legal_play"),
            case("A044-too-few", {"occupations": 1, "wood": 1}, {"play": "A044"}, {"can_play": False, "error": "prerequisite_not_met"}, scope="legal_play"),
            case("A044-too-many", {"occupations": 3, "wood": 1}, {"play": "A044"}, {"can_play": False, "error": "prerequisite_not_met"}, scope="legal_play"),
            case("A044-cost", {"occupations": 2, "wood": 0}, {"play": "A044"}, {"can_play": False, "error": "insufficient_goods"}, scope="legal_play"),
            case("A044-normal", {"round": 4}, {"play": "A044"}, {"rounds_with_food": 3}),
            case("A044-late", {"round": 13}, {"play": "A044"}, {"rounds_with_food": 2}),
        ],
    },
    "A045": {
        "post": "played_area",
        "effects": [
            effect("after_renovation",
                   [special("place_on_round_spaces", good="food", amount=1, rounds=6)],
                   cond=[cond("house_is", house="wood", negate=True)],
                   freq="once_per_game", dur="permanent"),
        ],
        "notes": "Once the house is no longer wooden: place 1 food on each of the next 6 round spaces.",
        "implementation_status": "in_progress",
        "tests": [
            case("A045-normal", {"house": "wood"}, {"renovate_to": "clay"},
                 {"rounds_with_food": 6}),
            case("A045-not-triggered", {"house": "wood"}, {"renovate_to": "wood"},
                 {"rounds_with_food": 0}),
            case("A045-once-per-game", {"house": "wood"},
                 {"renovate_to": "clay", "then_renovate_to": "stone"},
                 {"rounds_with_food": 6},
                 notes="once_per_game: the clay -> stone renovation must not "
                       "add a second batch of deliveries"),
        ],
    },
    "A046": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [special("place_on_round_spaces", good="food", amount=1, rounds=2)],
                   cond=[cond("worker_space_used", space="sheep_market")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each Sheep Market use places 1 food on each of the next 2 round spaces.",
        "tests": [
            case("A046-normal", {"round": 6}, {"use_space": "sheep_market"},
                 {"rounds_with_food": 2}),
            case("A046-late", {"round": 14}, {"use_space": "sheep_market"},
                 {"rounds_with_food": 1}),
        ],
    },
    "A047": {
        "post": "played_area",
        "effects": [
            effect("on_play",
                   [special("place_on_round_spaces", good="food", amount=1,
                            rounds=per(count("fence"), 1))]),
        ],
        "notes": "Place 1 food on each of the next round spaces, up to the number of fences built.",
        "implementation_status": "in_progress",
        "tests": [
            case("A047-normal", {"fences_built": 3, "round": 5}, {"play": "A047"},
                 {"rounds_with_food": 3}),
            case("A047-more-rounds", {"fences_built": 8, "round": 5}, {"play": "A047"},
                 {"rounds_with_food": 8}),
        ],
    },
    "A048": {
        "post": "played_area",
        "effects": [
            effect("after_wood_gain",
                   [exchange(give=[{"good": "wood", "amount": 1}],
                             receive=[{"good": "food", "amount": 3}])],
                   cond=[cond("resource_at_least", good="wood", n=5)],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
            effect("after_wood_gain", [exchange(give=[{"good": "wood", "amount": 1}],
                                               receive=[{"good": "food", "amount": 3}])],
                   cond=[cond("resource_at_least", good="wood", n=7)],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "After gaining wood: with 5+ wood may exchange 1 wood for 3 food; with 7+ wood must do so.",
        "tests": [
            case("A048-optional", {"wood": 5}, {"gain_wood": 1, "exchange": True},
                 {"wood_delta": -1, "food_delta": 3}),
            case("A048-mandatory", {"wood": 7}, {"gain_wood": 1, "exchange": False},
                 {"wood_delta": -1, "food_delta": 3}),
            case("A048-not-triggered", {"wood": 4}, {"gain_wood": 1, "exchange": True},
                 {"wood_delta": 1, "food_delta": 0}),
        ],
    },
    "A049": {
        "post": "played_area",
        "effects": [
            effect("round_start", [gain("food", 1)],
                   cond=[cond("accumulation_at_least", space="reed_bank", n=1),
                         cond("accumulation_grew_this_round", space="reed_bank")],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "Preparation phase: 1 food whenever 1 reed is placed on a non-empty Reed Bank.",
        "tests": [
            case("A049-normal", {"reed_bank_before": 1, "reed_bank_after": 2},
                 {"run_round": True}, {"food_delta": 1}),
            case("A049-not-triggered", {"reed_bank_before": 0, "reed_bank_after": 0},
                 {"run_round": True}, {"food_delta": 0}),
        ],
    },
    "A050": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [gain("food", 3), gain("food", 1, target="all_other_players")],
                   cond=[cond("worker_space_used", space="cattle_market"),
                         cond("any_player")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each Cattle Market use by any player: the owner gets 3 food and each other player 1.",
        "tests": [
            case("A050-normal", {"food": 0}, {"other_player_uses": "cattle_market"},
                 {"owner_food_delta": 3, "other_food_delta": 1}),
            case("A050-not-triggered", {"food": 0}, {"other_player_uses": "sheep_market"},
                 {"owner_food_delta": 0}),
        ],
    },
    "A051": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_worker_space", [gain("food", 2)],
                   cond=[cond("worker_space_used", space="fishing")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Each Fishing use also gives 2 food.",
        "tests": [
            case("A051-normal", {"food": 0}, {"use_space": "fishing"}, {"food_delta": 2}),
            case("A051-not-triggered", {"food": 0}, {"use_space": "forest"}, {"food_delta": 0}),
        ],
    },
    "A052": {
        "post": "played_area",
        "implementation_status": "in_progress",
        "effects": [
            effect("after_worker_space", [gain("food", 2)],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"]),
                         cond("accumulation_at_least", space="pig_market", n=1)],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Wood accumulation space with at least 1 boar on Pig Market: 2 extra food.",
        "tests": [
            case("A052-normal", {"pig_market_boars": 1}, {"use_space": "forest"},
                 {"food_delta": 2}),
            case("A052-not-triggered-no-boar", {"pig_market_boars": 0},
                 {"use_space": "forest"}, {"food_delta": 0}),
            case("A052-boar-threshold", {"pig_market_boars": 1}, {"use_space": "copse"},
                 {"food_delta": 2}),
            case("A052-grove-boundary", {"pig_market_boars": 2}, {"use_space": "grove"},
                 {"food_delta": 2}),
            case("A052-non-wood-space", {"pig_market_boars": 1},
                 {"use_space": "clay_pit"}, {"food_delta": 0}),
            case("A052-play-cost-and-prerequisite", {"round": 7, "wood": 1},
                 {"play": "A052"}, {"legal": True, "wood_spent": 1},
                 scope="legal_play"),
            case("A052-insufficient-wood", {"round": 7, "wood": 0},
                 {"play": "A052"}, {"legal": False, "wood_spent": 0},
                 scope="legal_play"),
            case("A052-before-prerequisite", {"round": 6, "wood": 1},
                 {"play": "A052"}, {"legal": False, "wood_spent": 0},
                 scope="legal_play"),
            case("A052-effect-after-space-event", {"pig_market_boars": 1, "food": 0},
                 {"use_space": "forest"}, {"food_delta": 2}),
        ],
    },
    "A053": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("returning_home_phase", [gain("food", 2)],
                   cond=[cond("resources_gained_in_work_phase_at_least", n=7)],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "Each returning-home phase before harvest: 2 food if at least 7 building resources were gained during that round's work phase, spent or not.",
        "tests": [
            case("A053-normal", {"resources_gained": 7}, {"run_round": True},
                 {"food_delta": 2}),
            case("A053-boundary", {"resources_gained": 6}, {"run_round": True},
                 {"food_delta": 0}),
            case("A053-eight", {"resources_gained": 8}, {"run_round": True},
                 {"food_delta": 2}),
            case("A053-spent-in-same-action",
                 {"resources_gained": 7, "resources_spent": 1},
                 {"run_round": True}, {"food_delta": 2}),
            case("A053-resource-market",
                 {"resources_gained": 7, "via": "resource_market"},
                 {"run_round": True}, {"food_delta": 2}),
            case("A053-card-gain",
                 {"resources_gained": 7, "via": "card_effect"},
                 {"run_round": True}, {"food_delta": 2}),
            case("A053-feed-same-harvest",
                 {"round": 4, "resources_gained": 7, "food": 2},
                 {"final_worker": True, "run_harvest": True},
                 {"preview_food": 4, "food_after_feeding": 0, "begging_cards": 0}),
            case("A053-old-save", {"resources_gained": 7},
                 {"load_save_and_finish_round": True}, {"food_delta": 2},
                 scope="saved_replay"),
        ],
    },
    "A058": {
        "post": "played_area",
        "effects": [
            effect("round_end",
                   [special("take_vegetable_from_one_field"),
                    exchange(give=[{"good": "vegetable", "amount": 1}],
                             receive=[{"good": "food", "amount": 3},
                                      {"good": "points", "amount": 1}])],
                   cond=[cond("round_in", values=[8, 10, 12])],
                   optional=True, freq="every_round", dur="permanent", decision="owner"),
        ],
        "notes": "Returning home in rounds 8/10/12: may take 1 vegetable from 1 field and exchange it for 3 food and 1 point.",
        "tests": [
            case("A058-normal", {"round": 8, "vegetable_fields": 1}, {"use_card": True},
                 {"food_delta": 3, "points_delta": 1, "vegetable_delta": -1}),
            case("A058-not-triggered", {"round": 9}, {"use_card": True},
                 {"food_delta": 0}),
        ],
    },
    "A059": {
        "post": "played_area",
        "effects": [
            effect("after_harvest_vegetable_gain",
                   [exchange(give=[{"good": "vegetable", "amount": 1}],
                             receive=[{"good": "food", "amount": 6}])],
                   cond=[cond("resource_at_least", good="vegetable", n=3)],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
            effect("after_harvest_vegetable_gain",
                   [exchange(give=[{"good": "vegetable", "amount": 1}],
                             receive=[{"good": "food", "amount": 6}])],
                   cond=[cond("resource_at_least", good="vegetable", n=4)],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "After harvesting vegetables: with 3+ may turn 1 vegetable into 6 food; with 4+ must do so.",
        "tests": [
            case("A059-optional", {"vegetable": 3}, {"harvest": True, "exchange": True},
                 {"vegetable_delta": -1, "food_delta": 6}),
            case("A059-mandatory", {"vegetable": 4}, {"harvest": True, "exchange": False},
                 {"vegetable_delta": -1, "food_delta": 6}),
            case("A059-not-triggered", {"vegetable": 2}, {"harvest": True, "exchange": True},
                 {"vegetable_delta": 0, "food_delta": 0}),
        ],
    },
    "A061": {
        "post": "played_area",
        "effects": [
            effect("after_harvest",
                   [special("bake_single_grain", food_per_grain=2,
                            counts_as_bake_bread=False)],
                   optional=True, freq="every_harvest", dur="permanent", decision="owner"),
        ],
        "notes": "After each field phase: may bake exactly 1 grain into food; not a Bake Bread action.",
        "tests": [
            case("A061-normal", {"grain": 1, "baking_improvement": True},
                 {"run_harvest": True, "bake": 1},
                 {"grain_delta": -1, "food_delta": 2}),
            case("A061-multiple", {"grain": 2, "baking_improvement": True},
                 {"run_harvest": True, "bake": 2}, {"grain_baked": 1}),
            case("A061-no-improvement", {"grain": 1, "baking_improvement": False},
                 {"run_harvest": True, "bake": 1}, {"grain_baked": 0}),
        ],
    },
    "A062": {
            "post": "played_area",
            "effects": [
                effect("harvest_feeding",
                       [exchange(give=[{"good": "grain",
                                        "amount": table("exchange_grain", {"1": 1, "2": 2, "3": 3})}],
                                 receive=[{"good": "food", "amount": 3},
                                          {"good": "points",
                                           "amount": table("exchange_points", {"1": 0, "2": 1, "3": 2})}])],
                       optional=True, freq="every_harvest", dur="permanent", decision="owner"),
            ],
            "notes": "Feeding phase: exchange 1/2/3 grain for exactly 3 food and 0/1/2 points.",
            "implementation_status": "in_progress",
            "tests": [
            case("A062-one", {"grain": 1}, {"run_harvest": True, "exchange": 1},
                 {"grain_delta": -1, "food_delta": 3, "points_delta": 0}),
            case("A062-two", {"grain": 2}, {"run_harvest": True, "exchange": 2},
                 {"grain_delta": -2, "food_delta": 3, "points_delta": 1}),
            case("A062-three", {"grain": 3}, {"run_harvest": True, "exchange": 3},
                 {"grain_delta": -3, "food_delta": 3, "points_delta": 2}),
            case("A062-not-enough", {"grain": 0}, {"run_harvest": True, "exchange": 1},
                 {"grain_delta": 0, "food_delta": 0, "points_delta": 0}),
            case("A062-insufficient-selected-amount", {"grain": 1},
                 {"run_harvest": True, "exchange": 2},
                 {"grain_delta": 0, "food_delta": 0, "points_delta": 0}),
            case("A062-decline", {"grain": 3}, {"run_harvest": True, "exchange": 0},
                 {"grain_delta": 0, "food_delta": 0, "points_delta": 0}),
        ],
    },
    "A065": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("before_sow", [gain("grain", 1)],
                   cond=[cond("sow_unconditional")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "At least 3 fields to play. Before each unconditional Sow action, gain 1 grain; the grain can pay for sowing in that same action. Sowing still triggers when combined with baking; baking alone and other non-Sow actions do not.",
        "tests": [
            case("A065-normal", {"grain": 0}, {"sow": 1}, {"grain_delta": 1}),
            case("A065-not-triggered", {"grain": 0}, {"use_space": "forest"},
                 {"grain_delta": 0}),
            case("A065-same-action-seed-payment",
                 {"card_played": True, "grain": 0, "empty_grain_fields": 1},
                 {"space": "grain_utilization", "sow": {"unconditional": True,
                  "plantings": [{"field": 0, "good": "grain", "amount": 1}]}},
                 {"grain_delta": 0, "sown_grain_fields": 1}, scope="integration",
                 notes="The pre-sow grain is paid as the seed for this action; no grain remains after sowing."),
            case("A065-baking-boundary",
                 {"card_played": True, "grain": 1, "empty_grain_fields": 1, "fireplace": True},
                 {"space": "grain_utilization", "sow": {"unconditional": True,
                  "bake": 1, "plantings": [{"field": 2, "good": "grain", "amount": 1}]}},
                 {"grain_after": 0, "food_delta": 2, "sown_grain_fields": 1}, scope="integration",
                 notes="Sowing still triggers A065 when Grain Utilization also bakes bread."),
            case("A065-bake-only",
                 {"card_played": True, "grain": 1, "fireplace": True},
                 {"space": "grain_utilization", "sow": {"bake": 1, "plantings": []}},
                 {"grain_after": 0, "food_delta": 2, "sown_grain_fields": 0}, scope="integration",
                 notes="Taking only the Bake Bread action does not trigger A065."),
            case("A065-field-prerequisite-boundary", {"fields": 2}, {"play_card": "A065"},
                 {"playable": False}, scope="legal_play",
                 notes="The minimum is 3 fields; exactly 3 fields is accepted by the paired Rust scenario test."),
        ],
    },
    "A066": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_worker_space", [gain("grain", 1)],
                   cond=[cond("worker_space_used", spaces=["sheep_market", "pig_market", "cattle_market"]),
                         cond("already_owns_animal_type")],
                   freq="every_use", dur="permanent", snap="before_event"),
        ],
        "notes": "Animal accumulation space while already owning that animal type before the action: 1 grain.",
        "tests": [
            case("A066-normal", {"owned": ["sheep"]}, {"use_space": "sheep_market"},
                 {"grain_delta": 1}),
            case("A066-not-triggered", {"owned": []}, {"use_space": "sheep_market"},
                 {"grain_delta": 0}),
        ],
    },
    "A069": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_on_round_spaces", good="vegetable", amount=1,
                                       offsets=[4, 7, 9])]),
        ],
        "notes": (
            "The 14-round cutoff follows the generic engine convention. The "
            "referenced 2016 rule sources do not explicitly state how A069 "
            "targets beyond round 14 resolve; options and impact are "
            "documented in the PR."
        ),
        "implementation_status": "implemented",
        "tests": [
            case("A069-normal", {"round": 3}, {"play": "A069"},
                 {"marked_rounds": [7, 10, 12], "immediate_vegetable_gain": 0,
                  "vegetable_per_round": {"7": 1, "10": 1, "12": 1}}),
            case("A069-late", {"round": 8}, {"play": "A069"},
                 {"marked_rounds": [12], "omitted_rounds_after_game_end": [15, 17]}),
            case("A069-final-round", {"round": 5}, {"play": "A069"},
                 {"marked_rounds": [9, 12, 14], "round_14_is_collectable": True}),
            case("A069-prerequisite", {"round": 3, "wood": 2, "occupations": 1},
                 {"play": "A069"}, {"legal": False, "reason": "prerequisite"},
                 scope="legal_play"),
            case("A069-cost", {"round": 3, "wood": 1, "occupations": 2},
                 {"play": "A069"}, {"legal": False, "reason": "insufficient_wood"},
                 scope="legal_play"),
            case("A069-player-counts", {"players": [2, 3, 4]},
                 {"check_player_count_eligibility": "A069"},
                 {"eligible_players": [2, 3, 4]}, scope="integration"),
        ],
    },
    "A115": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [action("sow", fields=1)],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "After a wood accumulation space: an extra Sow action for exactly 1 field.",
        "tests": [
            case("A115-normal", {"grain": 1}, {"use_space": "forest"},
                 {"sow_granted": True, "fields_allowed": 1}),
            case("A115-not-triggered", {"grain": 1}, {"use_space": "fishing"},
                 {"sow_granted": False}),
        ],
    },
    "A118": {
        "post": "played_area",
        "effects": [
            effect("harvest_field_phase", [gain("wood", 1)], freq="every_harvest"),
            effect("harvest_field_phase",
                   [exchange(give=[{"good": "food", "amount": 1}],
                             receive=[{"good": "wood", "amount": 1}])],
                   optional=True, freq="every_harvest", dur="permanent", order=1,
                   decision="owner", notes="up to twice per harvest"),
        ],
        "notes": "Field phase: 1 wood; may buy up to 2 more wood for 1 food each. The optional exchange is engine-plan-driven (FeedingPlan::a118_wood_buys, capped at 2) and never surfaces a PendingDecision during the harvest (PR #385 review fix).",
        "implementation_status": "tested",
        "tests": [
            case("A118-normal", {"wood": 0, "food": 2}, {"run_harvest": True, "buy": 2},
                 {"wood_delta": 3, "food_delta": -2}),
            case("A118-boundary", {"wood": 0, "food": 3}, {"run_harvest": True, "buy": 3},
                 {"wood_delta": 3, "food_delta": -2}),
        ],
    },
    "A121": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("clay", 1)]),
            effect("after_worker_space", [gain("clay", 1)],
                   cond=[cond("worker_space_used", spaces=["lessons", "clay_pit"])],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "On play and after each Lessons or Clay Pit use: 1 clay.",
        "tests": [
            case("A121-normal", {"clay": 0}, {"play": "A121"}, {"clay_delta": 1}),
            case("A121-lessons", {"clay": 0}, {"use_space": "lessons"}, {"clay_delta": 1}),
            case("A121-clay-pit", {"clay": 0}, {"use_space": "clay_pit"}, {"clay_delta": 1}),
            case("A121-extra-lessons", {"clay": 0}, {"use_space": "extra_lessons"},
                 {"clay_delta": 0}),
            case("A121-not-triggered", {"clay": 0}, {"use_space": "forest"},
                 {"clay_delta": 0}),
        ],
    },
    "A122": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_worker_space", [gain("clay", 2), gain("wood", 1)],
                   cond=[cond("worker_space_used", space="grain_utilization")],
                   freq="every_use", dur="permanent"),
        ],
        "checked_by": "Japanese printed card face and normal 2–4 player engine games",
        "checked_on": "2026-12-18",
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/A122.jpg",
                "language": "ja",
                "checked_on": "2026-12-18",
                "note": "Japanese printed card face: 1+, no cost, prerequisite or points; one bundle per Grain Utilization use.",
            },
        ],
        "notes": "Each Grain Utilization use also gives 2 clay and 1 wood, once whether the owner sows, bakes, or does both. Other spaces and other players’ actions do not trigger it.",
        "tests": [
            case("A122-normal", {"clay": 0, "wood": 0}, {"use_space": "grain_utilization"},
                 {"clay_delta": 2, "wood_delta": 1}),
            case("A122-not-triggered", {"clay": 0}, {"use_space": "forest"},
                 {"clay_delta": 0}),
        ],
    },
    "A123": {
        "implementation_status": "tested",
        "post": "played_area",
        "effects": [
            effect("passive",
                   [special("substitute_cost", scope="room_building",
                            material_from="clay_or_stone", material_to="wood",
                            ratio={"clay_or_stone": 2, "wood": 1}, max_per_room=1)],
                   optional=True, freq="always", dur="permanent", snap="live_state",
                   decision="owner",
                   notes="At payment, separately for each new room. Do not pool rooms."),
            effect("passive",
                   [special("substitute_cost", scope="renovation",
                            material_from="clay_or_stone", material_to="wood",
                            ratio={"clay_or_stone": 2, "wood": 1}, max_per_action=1)],
                   optional=True, freq="always", dur="permanent", snap="live_state",
                   decision="owner", order=1,
                   notes="At payment, once for the renovation, not once for each room."),
        ],
        "notes": "The owner may pay 1 wood instead of exactly 2 clay or 2 stone due. "
                 "This is not an exchange after construction. See the A123 erratum at "
                 "https://hobbyjapan.games/agricola_re/ and the printed card at "
                 "https://agricola.cloudfree.jp/wp-content/uploads/A123.jpg. "
                 "Live BGA gameplay has not been checked.",
        "tests": [
            case("A123-normal", {"room_cost": {"clay": 5, "reed": 2},
                                 "clay": 5, "wood": 1, "reed": 2},
                 {"build_rooms": 1, "substitute_rooms": [0]},
                 {"clay_spent": 3, "wood_spent": 1, "reed_spent": 2},
                 notes="The owner may choose wood even with enough clay."),
            case("A123-once-per-room", {"room_cost": {"stone": 5, "reed": 2},
                                        "stone": 6, "wood": 2, "reed": 4},
                 {"build_rooms": 2, "substitute_rooms": [0, 1]},
                 {"stone_spent": 6, "wood_spent": 2, "reed_spent": 4}),
            case("A123-one-room-only", {"room_cost": {"clay": 5, "reed": 2},
                                        "clay": 10, "wood": 2, "reed": 4},
                 {"build_rooms": 2, "substitute_rooms": [1]},
                 {"clay_spent": 8, "wood_spent": 1, "reed_spent": 4}),
            case("A123-no-double-in-one-room", {"room_cost": {"clay": 5, "reed": 2},
                                                "wood": 2, "clay": 5, "reed": 2},
                 {"build_rooms": 1, "substitute_rooms": [0, 0]},
                 {"payment_allowed": False, "supply_unchanged": True}),
            case("A123-renovate-to-clay", {"renovation_cost": {"clay": 2, "reed": 1},
                                           "clay": 0, "wood": 1, "reed": 1},
                 {"renovate_to": "clay", "substitutions": 1},
                 {"clay_spent": 0, "wood_spent": 1, "reed_spent": 1}),
            case("A123-renovate-to-stone", {"renovation_cost": {"stone": 4, "reed": 1},
                                            "stone": 4, "wood": 2, "reed": 1},
                 {"renovate_to": "stone", "substitutions": 1},
                 {"stone_spent": 2, "wood_spent": 1, "reed_spent": 1}),
            case("A123-no-double-renovation", {"renovation_cost": {"stone": 4, "reed": 1},
                                               "stone": 4, "wood": 2, "reed": 1},
                 {"renovate_to": "stone", "substitutions": 2},
                 {"payment_allowed": False, "supply_unchanged": True}),
            case("A123-needs-two", {"renovation_cost": {"clay": 1, "reed": 1},
                                    "clay": 1, "wood": 1, "reed": 1},
                 {"renovate_to": "clay", "substitutions": 1},
                 {"payment_allowed": False, "supply_unchanged": True}),
            case("A123-no-wooden-room", {"room_cost": {"wood": 5, "reed": 2},
                                          "wood": 5, "reed": 2},
                 {"build_rooms": 1, "substitute_rooms": [0]},
                 {"payment_allowed": False, "supply_unchanged": True}),
            case("A123-decline", {"room_cost": {"stone": 5, "reed": 2},
                                  "stone": 5, "wood": 1, "reed": 2},
                 {"build_rooms": 1, "substitute_rooms": []},
                 {"stone_spent": 5, "wood_spent": 0, "reed_spent": 2}),
        ],
    },
    "A124": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("before_worker_space", [gain("stone", 1)],
                   cond=[cond("round_space_in", values=[5, 6, 7])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": (
            "Earn 1 stone before using a card revealed in slots 5-7, even in a later round. "
            "Farmland is a fixed board space and never qualifies. The owner may pay for "
            "the current action with this stone."
        ),
        "tests": [
            case("A124-normal", {"round": 5, "revealed_round": 5},
                 {"use_space": "western_quarry"}, {"stone_bonus_delta": 1}),
            case("A124-not-triggered", {"round": 5}, {"use_space": "farmland"},
                 {"stone_delta": 0}),
            case("A124-previously-revealed", {"round": 8, "revealed_round": 5},
                 {"use_space": "western_quarry"}, {"stone_bonus_delta": 1}),
        ],
    },
    "A126": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A126 entry: Each time before you use an action space card on round spaces 1/2/3/4, you get 1 wood/clay/reed/stone.",
            },
        ],
        "effects": [
            effect("before_worker_space",
                   [gain(table("round_space", {"1": "wood", "2": "clay", "3": "reed", "4": "stone"}), 1)],
                   cond=[cond("round_space_in", values=[1, 2, 3, 4])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Before using an action space card on rounds 1/2/3/4: 1 wood/clay/reed/stone.",
        "implementation_status": "tested",
        "tests": [
            case("A126-round1", {"round": 6}, {"use_round_space": 1}, {"wood_delta": 1}),
            case("A126-round4", {"round": 6}, {"use_round_space": 4}, {"stone_delta": 1}),
            case("A126-not-triggered", {"round": 6}, {"use_round_space": 5},
                 {"wood_delta": 0}),
        ],
    },
    "A127": {
        "post": "played_area",
        "effects": [
            effect("passive", [capacity(scope="card", person_capacity=1,
                                       until_round=9)],
                   freq="always", dur="permanent", snap="live_state"),
            effect("round_end", [special("remove_person_if_no_housing")],
                   cond=[cond("round_in", values=[9])],
                   freq="once_per_game", dur="permanent", order=1),
        ],
        "notes": "Houses 1 person until the round-9 returning-home phase; then removed if no other room exists.",
        "tests": [
            case("A127-normal", {"family": 2, "rooms": 2}, {"play": "A127"},
                 {"housing_capacity": 3}),
            case("A127-expiry", {"round": 9, "no_other_housing": True}, {"run_round": True},
                 {"person_removed": True}),
            case("A127-kept", {"round": 9, "no_other_housing": False}, {"run_round": True},
                 {"person_removed": False}),
        ],
    },
    "A128": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space", [special("build_room_with_discount",
                                                  discount={"clay": 1, "stone": 2})],
                   cond=[cond("worker_space_used", space="reed_bank"),
                         cond("other_player_only")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "When another player uses Reed Bank: may build a room with 1 clay or 2 stone cheaper.",
        "tests": [
            case("A128-normal", {"other_player_uses": "reed_bank"}, {"build_room": True},
                 {"clay_discount": 1}),
            case("A128-not-triggered", {"owner_uses": "reed_bank"}, {"build_room": True},
                 {"clay_discount": 0}),
            case("A128-stone-discount", {"other_player_uses": "reed_bank", "house": "stone"},
                 {"build_room": True}, {"stone_discount": 2, "stone_paid": 3, "reed_paid": 2}),
            case("A128-wood-no-discount", {"other_player_uses": "reed_bank", "house": "wood"},
                 {"build_room": True}, {"discount": 0, "wood_paid": 5, "reed_paid": 2}),
            case("A128-boundary-no-site",
                 {"other_player_uses": "reed_bank", "farm": "no_adjacent_empty_cell"},
                 {"build_room": True}, {"room_built": False, "resources_paid": False}),
            case("A128-insufficient-resource",
                 {"other_player_uses": "reed_bank", "house": "clay", "clay": 4, "reed": 1},
                 {"build_room": True}, {"room_built": False, "resources_paid": False}),
            case("A128-every-use-repeat",
                 {"other_player_uses": "reed_bank", "house_changes_between_uses": True},
                 {"build_room": True}, {"rooms_built": 2, "price_at_each_use": True}),
        ],
    },
    "A129": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [special("use_other_space_with_same_person", even_occupied=True)],
                   cond=[cond("worker_space_used", spaces=["farm_expansion", "grain_seeds"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After Farm Expansion or Grain Seeds: may use the other space with the same person, even if occupied.",
        "tests": [
            case("A129-normal", {"used": "farm_expansion"}, {"use_other": True},
                 {"other_space_used": "grain_seeds", "even_occupied": True}),
            case("A129-declined", {"used": "farm_expansion"}, {"use_other": False},
                 {"other_space_used": None}),
        ],
    },
    "A130": {
        "post": "played_area",
        "effects": [
            effect("passive", [special("reuse_second_person_space", once_per_round=True)],
                   freq="always", dur="permanent", snap="live_state"),
        ],
        "notes": "Once per round, when placing the 3rd-or-later person, the owner may reuse the action space where their own 2nd person of the round stands. Implemented in src/cards/per_card/a130.rs as CardEffect::Passive with PassiveRule::ReuseOwnSecondPersonSpaceOncePerRound, read live by engine::a130_shared_space (2nd-person space from RoundPlacementHistory; a later own record on that space means the once-per-round reuse is spent; Meeting Place and virtual spaces excluded) and admitted by the shared-space gates. A130-normal / A130-twice are pinned by src/cards/per_card/a130.rs unit tests.",
        "tests": [
            case("A130-normal", {"people_placed": 3}, {"reuse": True},
                 {"reuse_allowed": True}),
            case("A130-twice", {"people_placed": 3}, {"reuse": True, "already_used": True},
                 {"reuse_allowed": False}),
        ],
    },
    "A131": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A131 entry: Each time after you build Joinery, Pottery, or Basketmaker's Workshop, you can play up to 2 occupations without paying an occupation cost.",
            },
        ],
        "effects": [
            effect("after_improvement",
                   [action("play_occupation", free=True, max_count=2)],
                   cond=[cond("improvement_built_in", kinds=["joinery", "pottery", "basketmakers_workshop"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After building Joinery, Pottery and Basketmaker's Workshop: up to 2 free occupations.",
        "tests": [
            case("A131-normal", {}, {"build_improvement": "joinery"}, {"free_occupations": 2}),
            case("A131-incomplete", {}, {"build_improvement": "fireplace"},
                 {"free_occupations": 0}),
        ],
    },
    "A132": {
        "post": "played_area",
        "effects": [
            effect("before_sow",
                   [spend("grain", 1, source="owner_supply", target="other_player"),
                    points(1)],
                   cond=[cond("other_player_only"), cond("sow_unconditional")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Before another player's unconditional Sow: may give them 1 grain for 1 point.",
        "tests": [
            case("A132-normal", {"grain": 1},
                 {"other_player_sows": True, "give": True, "timing": "before_sow"},
                 {"grain_delta": -1, "points_delta": 1, "recipient_grain_delta": 1,
                  "point_awarded_before_sow": True}),
            case("A132-declined", {"grain": 1}, {"other_player_sows": True, "give": False},
                 {"grain_delta": 0, "points_delta": 0, "recipient_grain_delta": 0}),
            case("A132-owner-sows", {"grain": 1}, {"owner_sows": True},
                 {"grain_delta": 0, "points_delta": 0}),
            case("A132-constrained-sow", {"grain": 1},
                 {"other_player_sows": True, "sow_unconditional": False},
                 {"grain_delta": 0, "points_delta": 0}),
            case("A132-unconditional-sow-boundary", {"grain": 1},
                 {"other_player_sows": True, "sow_unconditional": True, "give": True},
                 {"grain_delta": -1, "points_delta": 1}),
            case("A132-no-grain-to-pay", {"grain": 0},
                 {"other_player_sows": True, "sow_unconditional": True, "give": True},
                 {"grain_delta": 0, "points_delta": 0, "recipient_grain_delta": 0}),
            case("A132-before-sow-timing", {"grain": 1},
                 {"other_player_sows": True, "sow_unconditional": True, "give": True,
                  "event_order": ["transfer_grain", "gain_point", "sow"]},
                 {"grain_delta": -1, "points_delta": 1, "point_awarded_before_sow": True,
                  "transfer_precedes_sow": True}),
        ],
    },
    "A135": {
            "post": "played_area",
            "effects": [
                effect("on_play", [gain("wood", table("remaining_rounds", {"1": 1, "3": 2, "6": 3, "9": 4}))]),
                effect("end_scoring", [{"operation": "gain_points", "target": "other",
                                        "params": {"points": table("all_animal_threshold", {"2": 1, "3": 3, "4": 5}),
                                                   "applies_to": "all_players"}}],
                       freq="end_of_game", dur="permanent", snap="live_state", order=1),
            ],
            "notes": "1/2/3/4 wood for 1/3/6/9 rounds left; at scoring every player with 2+/3+/4+ of each animal type gains 1/3/5 bonus points.",
            "implementation_status": "in_progress",
            "tests": [
                case("A135-normal", {"remaining_rounds": 6}, {"play": "A135"}, {"wood_delta": 3}),
                case("A135-score", {"sheep": 3, "boar": 3, "cattle": 3},
                     {"end_scoring": True}, {"points_delta": 3}),
                case("A135-not-triggered", {"sheep": 2, "boar": 3, "cattle": 3},
                     {"end_scoring": True}, {"points_delta": 1},
                     notes="The 3-each tier is not reached, but the lower printed 2-each tier still scores 1 point."),
                case("A135-below-minimum-threshold", {"sheep": 1, "boar": 3, "cattle": 3},
                     {"end_scoring": True}, {"points_delta": 0},
                     notes="Every animal type must reach at least 2; excess boar and cattle cannot compensate for one sheep."),
                case("A135-nonmatching-round-boundaries",
                     {"remaining_rounds_not_in_printed_table": [2, 4, 5, 7, 8, 10, 11, 12, 13, 14]},
                     {"play": "A135"}, {"wood_delta": 0},
                     notes="Each nonmatching remaining-round value is tested; only 1, 3, 6, and 9 award wood."),
                case("A135-zero-cost-and-scoring-timing",
                     {"wood": 2, "clay": 3, "reed": 1, "stone": 2, "food": 4,
                      "grain": 2, "vegetable": 1, "sheep": 1, "boar": 1, "cattle": 1,
                      "remaining_rounds": 6},
                     {"play": "A135", "then_end_scoring_after_animals_reach_3_each": True},
                     {"cost_paid": [], "wood_delta": 3, "other_goods_delta": 0,
                      "points_on_play": 0, "end_scoring_points_after_threshold": 3},
                     scope="integration",
                     notes="The occupation has no printed cost. Its wood is gained immediately; the animal bonus is evaluated later from end-scoring state."),
            ],
        },
    "A136": {
        "post": "played_area",
        "checked_on": "2026-12-06",
        "implementation_status": "tested",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A136 entry: 3/6/9 complete rounds -> 2/3/4 wood; scoring applies to each player.",
            },
        ],
        "effects": [
            effect("on_play", [gain("wood", table("remaining_rounds", {"3": 2, "6": 3, "9": 4}))]),
            effect("end_scoring",
                   [{"operation": "gain_points", "target": "other",
                     "params": {"points": table("all_resource_threshold", {"1": 1, "2": 3, "3": 5}),
                                "applies_to": "all_players"}}],
                   freq="end_of_game", dur="permanent", snap="live_state", order=1),
        ],
        "notes": "2/3/4 wood for 3/6/9 complete rounds left; at scoring 1/3/5 points for 1+/2+/3+ of each building resource (all players).",
        "tests": [
            case("A136-normal", {"remaining_rounds": 9}, {"play": "A136"}, {"wood_delta": 4}),
            case("A136-score", {"wood": 3, "clay": 3, "reed": 3, "stone": 3},
                 {"end_scoring": True}, {"points_delta": 5}),
        ],
    },
    "A137": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [special("take_from_other_accumulation", count=1)],
                   cond=[cond("worker_space_used", spaces=["sheep_market", "reed_bank"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "implementation_status": "tested",
        "notes": ("Sheep Market or Reed Bank use: may take 1 good from the respective other "
                  "accumulation space. Implemented as CardEffect::AfterWorkerOptionalTakeOtherAccumulation "
                  "(optional owner confirmation); tests in src/cards/band_a.rs "
                  "(a137_riverside_shepherd_tests)."),
        "tests": [
            case("A137-sheep", {"reed_bank_reed": 2}, {"use_space": "sheep_market", "take": True},
                 {"reed_delta": 1}),
            case("A137-reed", {"sheep_market_sheep": 1}, {"use_space": "reed_bank", "take": True},
                 {"sheep_delta": 1}),
            case("A137-empty", {"reed_bank_reed": 0}, {"use_space": "sheep_market", "take": True},
                 {"reed_delta": 0}),
        ],
    },
    "A138": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_worker_space",
                   [spend("wood", 1),
                    gain("food", per(count("person"), 1)), gain("reed", 1)],
                   cond=[cond("worker_space_used", space="fishing")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Fishing use: may pay 1 wood for 1 food per person and 1 reed.",
        "tests": [
            case("A138-normal", {"wood": 1, "people": 3}, {"use_space": "fishing", "pay": True},
                 {"wood_delta": -1, "food_delta": 3, "reed_delta": 1}),
            case("A138-declined", {"wood": 1, "people": 3}, {"use_space": "fishing", "pay": False},
                 {"wood_delta": 0}),
        ],
    },
    "A140": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect("after_worker_space",
                   [gain("food", {"op": "count", "args": ["clay_on_other_accumulation"]})],
                   cond=[cond("worker_space_used", spaces=["clay_pit", "hollow"])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Clay Pit or Hollow use: food equal to the clay on the respective other accumulation space.",
        "tests": [
            case("A140-normal", {"other_space_clay": 2}, {"use_space": "clay_pit"},
                 {"food_delta": 2}),
            case("A140-empty", {"other_space_clay": 0}, {"use_space": "hollow"},
                 {"food_delta": 0}),
        ],
    },
    "A099": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect(
                "end_scoring",
                [
                    {
                        "operation": "gain_points",
                        "target": "owner",
                        "params": {
                            "points": {
                                "op": "multiply",
                                "args": [
                                    {"op": "custom", "args": ["count", "pastures_at_least_3_spaces"]},
                                    2,
                                ],
                            }
                        },
                    }
                ],
                optional=False,
                freq="end_of_game",
                dur="permanent",
                snap="live_state",
                order=0,
                decision="none",
            )
        ],
        "notes": "Scoring: 2 bonus points per own pasture covering at least 3 farmyard spaces.",
        "checked_on": "2026-11-09",
        "tests": [
            case("A099-normal", {"card_played": True, "pastures_covering": [4, 2]}, {"end_scoring": True}, {"bonus_points": 4}),
            case("A099-not-triggered", {"card_played": True, "pastures_covering": [2]}, {"end_scoring": True}, {"bonus_points": 0}),
            case("A099-boundary", {"card_played": True, "pastures_covering": [3]}, {"end_scoring": True}, {"bonus_points": 2}, notes="Exactly 3 farmyard spaces qualifies a pasture."),
        ],
    },
    "A101": {
        "post": "played_area",
        "implementation_status": "in_progress",
        "effects": [
            effect(
                "end_scoring",
                [
                    {
                        "operation": "gain_points",
                        "target": "owner",
                        "params": {
                            "points": {"op": "custom", "args": ["count", "cooking_improvements"]}
                        },
                    }
                ],
                optional=False,
                freq="end_of_game",
                dur="permanent",
                snap="live_state",
                order=0,
                decision="none",
            )
        ],
        "notes": "Scoring: 1 bonus point per own cooking improvement (pot icon category).",
        "checked_on": "2026-11-09",
        "tests": [
            case("A101-normal", {"card_played": True, "improvements": {"cooking": 1, "oven": 1}}, {"end_scoring": True}, {"bonus_points": 1}, notes="Only cooking (pot icon) improvements count; oven-only ones do not."),
            case("A101-not-triggered", {"card_played": True, "improvements": {"cooking": 0, "oven": 2}}, {"end_scoring": True}, {"bonus_points": 0}),
            case("A101-boundary", {"card_played": True, "improvements": {"cooking": 2}}, {"end_scoring": True}, {"bonus_points": 2}),
        ],
    },
    "A104": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect(
                "harvest_field_phase",
                [
                    {
                        "operation": "gain_resource",
                        "target": "owner",
                        "params": {
                            "good": "wood",
                            "amount": {"op": "custom", "args": ["count", "wood_accumulation_spaces_with_exactly_2"]},
                        },
                    },
                    {
                        "operation": "gain_resource",
                        "target": "owner",
                        "params": {
                            "good": "food",
                            "amount": {"op": "custom", "args": ["count", "wood_accumulation_spaces_with_at_least_3"]},
                        },
                    },
                ],
                optional=False,
                freq="every_harvest",
                dur="instant",
                snap="after_event",
                order=0,
                decision="none",
                notes="Counts wood remaining on wood accumulation spaces at the field phase.",
            )
        ],
        "notes": "At each harvest field phase: 1 wood per wood accumulation space holding exactly 2 wood and 1 food per space holding at least 3.",
        "checked_on": "2026-11-09",
        "tests": [
            case("A104-normal", {"card_played": True, "wood_spaces": {"forest": 2, "copse": 2}}, {"advance_to_harvest_field_phase": True}, {"owner_wood_delta": 2, "owner_food_delta": 0}),
            case("A104-boundary", {"card_played": True, "wood_spaces": {"forest": 4}}, {"advance_to_harvest_field_phase": True}, {"owner_wood_delta": 0, "owner_food_delta": 1}),
            case("A104-not-triggered", {"card_played": True, "wood_spaces": {}}, {"advance_to_harvest_field_phase": True}, {"owner_wood_delta": 0, "owner_food_delta": 0}, notes="Wood counts of 0-1 give nothing."),
        ],
    },
    "A106": {
        "post": "played_area",
        "implementation_status": "tested",
        "effects": [
            effect(
                "harvest_field_phase",
                [
                    {
                        "operation": "gain_resource",
                        "target": "owner",
                        "params": {
                            "good": "food",
                            "amount": {
                                "op": "add",
                                "args": [
                                    {
                                        "op": "multiply",
                                        "args": [
                                            {"op": "custom", "args": ["count", "fields_harvested_last_grain"]},
                                            2,
                                        ],
                                    },
                                    {"op": "custom", "args": ["count", "fields_harvested_last_vegetable"]},
                                ],
                            },
                        },
                    }
                ],
                optional=False,
                freq="every_harvest",
                dur="instant",
                snap="after_event",
                order=0,
                decision="none",
                notes="Counts fields whose last grain / last vegetable was taken in this field phase.",
            )
        ],
        "notes": "Each harvest field phase: 2 food per own field emptied of its last grain plus 1 food per field emptied of its last vegetable.",
        "checked_on": "2026-11-09",
        "tests": [
            case("A106-normal", {"card_played": True, "field_phase_takes": [{"field": 0, "crop": "grain", "taken": 3, "left": 0}]}, {"advance_to_harvest_field_phase": True}, {"owner_food_delta": 2}),
            case("A106-vegetable", {"card_played": True, "field_phase_takes": [{"field": 0, "crop": "vegetable", "taken": 1, "left": 0}]}, {"advance_to_harvest_field_phase": True}, {"owner_food_delta": 1}, notes="Taking a field's last vegetable gives 1 food."),
            case("A106-not-triggered", {"card_played": True, "field_phase_takes": [{"field": 0, "crop": "grain", "taken": 2, "left": 1}]}, {"advance_to_harvest_field_phase": True}, {"owner_food_delta": 0}, notes="Only taking the very last grain or vegetable counts, per field."),
        ],
    },
    "A141": {
        "post": "played_area",
        "implementation_status": "tested",
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/A141.jpg",
                "language": "ja",
                "checked_on": "2026-12-19",
                "note": "Printed eligibility and the start of returning home with both spaces occupied.",
            },
        ],
        "effects": [
            effect("returning_home_phase", [gain("vegetable", 1)],
                   cond=[cond("space_occupied", space="day_laborer"),
                         cond("space_occupied", space="grain_seeds")],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "At the start of each returning-home phase: 1 vegetable if both Day Laborer and Grain Seeds are occupied.",
        "tests": [
            case("A141-normal", {"day_laborer_occupied": True, "grain_seeds_occupied": True},
                 {"run_round": True}, {"vegetable_delta": 1}),
            case("A141-not-triggered", {"day_laborer_occupied": True, "grain_seeds_occupied": False},
                 {"run_round": True}, {"vegetable_delta": 0}),
            case("A141-neither-occupied", {"day_laborer_occupied": False, "grain_seeds_occupied": False},
                 {"run_round": True}, {"vegetable_delta": 0}),
            case("A141-feed", {"round": 4, "day_laborer_occupied": True, "grain_seeds_occupied": True},
                 {"run_harvest": True, "feed_vegetables_first": True},
                 {"preview_vegetables_delta": 1, "vegetable_used_to_feed": 1}),
        ],
    },
    "A144": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_rewards_on_card",
                                       rewards=[{"trigger": "pastures_at_least", "n": 3,
                                                 "good": "reed", "amount": 3},
                                                {"trigger": "field_tiles_at_least", "n": 5,
                                                 "good": "clay", "amount": 4}])]),
        ],
        "notes": "Place 3 reed and 4 clay on the card; the next player reaching 3 pastures / 5 field tiles takes them (not retroactive).",
        "tests": [
            case("A144-normal", {"pastures": 2}, {"play": "A144"},
                 {"rewards_pending": 2}),
            case("A144-claim", {"pastures": 3, "rewards_pending": 2}, {"claim": "reed"},
                 {"reed_delta": 3, "rewards_pending": 1}),
            case("A144-not-retroactive", {"pastures": 4}, {"play": "A144"},
                 {"reeds_claimable": False}),
        ],
    },
    "A145": {
        "post": "played_area",
        "effects": [
            effect("after_harvest", [gain("reed", 1)],
                   freq="every_harvest", dur="permanent"),
        ],
        "notes": "At the end of each harvest: 1 reed from the general supply. Fires from the post-field harvest-tail dispatch (after feeding/breeding), not at the field phase (PR #385 review fix).",
        "implementation_status": "tested",
        "tests": [
            case("A145-normal", {"reed": 0}, {"run_harvest": True}, {"reed_delta": 1}),
        ],
    },
    "A146": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [gain(table("food_taken", {"2": "stone", "3": "reed", "4": "clay", "5": "wood"}), 1)],
                   cond=[cond("worker_space_used", space="any_food_accumulation"),
                         cond("food_taken_in", values=[2, 3, 4, 5])],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Whenever the owner takes exactly 2/3/4/5 food from any food accumulation space, also gain 1 stone/reed/clay/wood respectively; 1 or 6+ food gives no bonus. Fixed-food actions and non-food accumulations are outside the scope.",
        "implementation_status": "tested",
        "tests": [
            case("A146-one", {"food_taken": 1}, {"use_space": "fishing"}, {"stone_delta": 0}),
            case("A146-two", {"food_taken": 2}, {"use_space": "fishing"}, {"stone_delta": 1}),
            case("A146-three", {"food_taken": 3}, {"use_space": "fishing"}, {"reed_delta": 1}),
            case("A146-four", {"food_taken": 4}, {"use_space": "fishing"}, {"clay_delta": 1}),
            case("A146-five", {"food_taken": 5}, {"use_space": "fishing"}, {"wood_delta": 1}),
            case("A146-six", {"food_taken": 6}, {"use_space": "fishing"},
                 {"wood_delta": 0, "stone_delta": 0}),
            case("A146-traveling-players-three", {"food_taken": 3},
                 {"use_space": "traveling_players"}, {"reed_delta": 1}),
            case("A146-non-food-accumulation", {"wood": 3},
                 {"use_space": "forest"}, {"wood_delta": 3, "food_delta": 0}),
            case("A146-fixed-food-action", {}, {"use_space": "day_laborer"},
                 {"food_delta": 2, "stone_delta": 0, "reed_delta": 0,
                  "clay_delta": 0, "wood_delta": 0}),
            case("A146-before-play-not-retroactive", {"food_taken": 2},
                 {"use_space": "fishing", "card_played": False}, {"stone_delta": 0}),
            case("A146-costless-play", {"food": 2, "wood": 1, "card_in_hand": True},
                 {"play_occupation": "A146"},
                 {"food_delta": 0, "wood_delta": 0, "card_played": True}),
        ],
    },
    "A147": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [spend("food", 1),
                    gain(table("market_animal", {"sheep_market": "sheep",
                                                 "pig_market": "boar",
                                                 "cattle_market": "cattle"}), 1)],
                   cond=[cond("worker_space_used", spaces=["sheep_market", "pig_market", "cattle_market"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Animal market use: may buy 1 more animal of the same type for 1 food.",
        "tests": [
            case("A147-sheep", {"food": 1, "sheep": 0}, {"use_space": "sheep_market", "buy": True},
                 {"food_delta": -1, "sheep_delta": 1}),
            case("A147-declined", {"food": 1}, {"use_space": "sheep_market", "buy": False},
                 {"food_delta": 0}),
        ],
    },
    "A148": {
        "post": "played_area",
        "effects": [
            effect("passive", [capacity(scope="card", animal_capacity="unlimited",
                                       until="feeding_phase_of_harvest")],
                   freq="always", dur="permanent", snap="live_state"),
            effect("harvest_feeding", [special("move_card_animals_to_fields")],
                   freq="every_harvest", dur="permanent", order=1),
        ],
        "notes": "Animals may be kept on the card until the feeding phase of the next harvest."
                 + HOLDING_REVIEW_NOTES,
        "implementation_status": "tested",
        "checked_on": "2026-12-02",
        "tests": [
            case("A148-normal", {"sheep": 3, "capacity_full": True}, {"play": "A148"},
                 {"animals_on_card": 3}),
            case("A148-harvest", {"animals_on_card": 3}, {"run_harvest": True},
                 {"animals_on_card": 0}),
            case("A148-capacity-follows-feeding-phases",
                 {"feeding_phases_completed": 2}, {"play": "A148"},
                 {"sheep_capacity": 2},
                 notes="Capacity equals the number of completed food supply "
                       "phases (2)."),
            case("A148-sheep-only", {"feeding_phases_completed": 1},
                 {"gain_animal": "boar"}, {"place_rejected": True},
                 notes="Only sheep may be kept on this card; a boar is rejected."),
        ],
    },
    "A149": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [action("build_rooms", reed_discount_per_room=1)],
                   cond=[cond("worker_space_used", space="traveling_players")],
                   optional=True, freq="every_use", dur="permanent", decision="owner",
                   notes="The owner may decline; each room built in this extra action costs one fewer reed."),
        ],
        "notes": "Using Traveling Players grants an optional extra Build Rooms action. The owner may choose an ordered sequence of legal room sites and build each room for one fewer reed. Optionality follows the user's explicit rule decision; the 2016 rulebook does not independently settle it.",
        "tests": [
            case("A149-normal-two-rooms",
                 {"players": 4, "house": "wood", "played_card": "A149", "wood": 10,
                  "reed": 2, "two_sequential_room_sites": True},
                 {"use_space": "traveling_players",
                  "build_rooms": ["first_legal_site", "next_legal_site"]},
                 {"additional_action": "build_rooms", "rooms_built": 2, "wood_paid": 10,
                  "reed_paid": 2, "reed_discount_per_room": 1}, "integration"),
            case("A149-one-room-reed-boundary",
                 {"players": 4, "house": "wood", "played_card": "A149", "wood": 10,
                  "reed": 1, "two_sequential_room_sites": True},
                 {"use_space": "traveling_players", "build_rooms": ["first_legal_site"]},
                 {"rooms_built": 1, "wood_paid": 5, "reed_paid": 1,
                  "second_room_unaffordable": True}, "integration"),
            case("A149-declined",
                 {"players": 4, "house": "wood", "played_card": "A149", "wood": 5,
                  "reed": 1, "at_least_one_legal_room_site": True},
                 {"use_space": "traveling_players", "build_rooms": []},
                 {"additional_action_declined": True, "rooms_built": 0,
                  "wood_paid": 0, "reed_paid": 0}, "integration"),
            case("A149-not-triggered",
                 {"players": 4, "house": "wood", "played_card": "A149", "wood": 5,
                  "reed": 1},
                 {"use_space": "fishing"},
                 {"additional_action": False, "rooms_built": 0,
                  "wood_paid_for_rooms": 0, "reed_paid_for_rooms": 0}, "integration"),
            case("A149-normal-room-cost",
                 {"players": 4, "house": "wood", "played_card": "A149", "wood": 5,
                  "reed": 2},
                 {"use_space": "farm_expansion", "build_rooms": ["first_legal_site"]},
                 {"rooms_built": 1, "wood_paid": 5, "reed_paid": 2,
                  "a149_discount_applied": False}, "integration"),
            case("A149-player-count",
                 {"card_kind": "occupation", "cost": [], "prerequisites": [],
                  "printed_points": 0},
                 {"player_counts": [2, 3, 4]},
                 {"eligible": {"2": False, "3": False, "4": True}}, "legal_play"),
        ],
        "status": "bga_checked",
        "unresolved": [],
        "implementation_status": "implemented",
        "checked_on": "2026-12-10",
        "checked_by": "AI source comparison and user rule decision",
    },
    "A150": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [choice(options=[{"kind": "action", "action": "fencing"},
                                    {"kind": "action", "action": "build_stables"},
                                    {"kind": "action", "action": "build_rooms"}])],
                   cond=[cond("worker_space_used", space="traveling_players"),
                         cond("other_player_only")],
                   optional=True, freq="every_use", dur="permanent", decision="owner",
                   notes="The owner may decline; the stable option is resolved by the "
                        "handler at the normal 2-wood price on a valid cell, while the "
                        "fencing and room options are granted as the printed action "
                        "choices."),
        ],
        "notes": "When another player uses Traveling Players (小劇場): may take one of "
                 "Fencing / Build Stables / Build Rooms. Trigger space and option set "
                 "corrected to the ledger print text on 2026-12-20 (audit source: "
                 "docs/a-band-a085-a168-selection-2026-12-08.md §6.1, BGA wiki re-fetch); "
                 "handler: a150_on_other_traveling_players in "
                 "src/other_player_interrupt_t3_ops.rs.",
        "tests": [
            case("A150-normal", {"other_player_uses": "traveling_players"},
                 {"choose": "build_stables"},
                 {"action_granted": "build_stables", "wood_paid": 2, "stable_built": True}),
            case("A150-not-triggered", {"owner_uses": "traveling_players"},
                 {"choose": "build_stables"}, {"action_granted": None}),
            case("A150-farmland-no-longer-triggers",
                 {"other_player_uses": "farmland"}, {"choose": "build_stables"},
                 {"action_granted": None},
                 notes="The legacy farmland trigger was a mis-transcription; the printed "
                       "trigger is the accumulation space 小劇場 (traveling_players)."),
            case("A150-stable-target-boundary",
                 {"other_player_uses": "traveling_players", "farm": "cell_0_is_room"},
                 {"choose": "build_stables", "cell": 0},
                 {"stable_built": False, "wood_paid": 0}),
            case("A150-insufficient-wood",
                 {"other_player_uses": "traveling_players", "wood": 1},
                 {"choose": "build_stables", "cell": 2},
                 {"stable_built": False, "wood_paid": 0}),
            case("A150-every-use-repeat",
                 {"other_player_uses": "traveling_players", "wood": 4,
                  "sequential_uses": 2},
                 {"choose": "build_stables"},
                 {"stables_built": 2, "wood_paid_total": 4}),
            case("A150-state-at-each-use",
                 {"other_player_uses": "traveling_players", "wood": 4},
                 {"choose": "build_stables", "same_cell_twice": True},
                 {"first_stable_built": True, "second_rejected": True,
                  "wood_paid_total": 2},
                 notes="Each trigger evaluates the farm as of that use "
                       "(snapshot: after_event); the rejected second attempt pays nothing."),
            case("A150-printed-options-grant",
                 {"other_player_uses": "traveling_players"},
                 {"choose": "build_rooms"},
                 {"action_granted": "build_rooms", "wood_paid": 0, "room_built": False}),
        ],
    },
    "A151": {
        "post": "played_area",
        "effects": [
            effect("round_start", [special("copy_unused_round_card_effect")],
                   cond=[cond("round_space_in", values=[1, 2, 3, 4]),
                         cond("round_space_unused")],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "Round start in rounds 1-4: an unused round action space card grants its effect (without a person).",
        "tests": [
            case("A151-normal", {"round": 2, "unused_round_cards": 1}, {"start_round": 2},
                 {"effect_copied": True, "person_placed": 0}),
            case("A151-not-triggered", {"round": 5, "unused_round_cards": 1}, {"start_round": 5},
                 {"effect_copied": False}),
        ],
    },
    "A152": {
        "post": "played_area",
        "checked_on": "2026-12-21",
        "extra_references": [
            {
                "url": "https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf",
                "language": "en",
                "checked_on": "2026-12-20",
                "note": "2016年改訂版Lookout公式ルール",
            },
            {"url": "https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf#page=11", "language": "en", "checked_on": "2026-12-21", "note": "Both board spaces are Lessons under the revised rules"},
        ],
        "effects": [
            effect("returning_home_phase", [spend("food", 1), action("play_occupation_from_hand")],
                   cond=[cond("lessons_returned_count", equals=0)],
                   optional=True, freq="every_round", dur="permanent", decision="owner"),
        ],
        "status": "needs_resolution",
        "unresolved": ["Runtime candidate requires official Rust and browser verification of returning-home choices, harvest ordering and save replay."],
        "notes": "帰宅時、全席で通常授業・追加授業から戻った人物が0人なら、本人は職業コスト食料1で手札の職業1枚を出してよい（4人限定）。Rust・ブラウザの正式確認は未完了。",
        "tests": [
            case("A152-normal", {"lessons_returned_count":0,"players":4,"food":1}, {"use_card": True}, {"food_delta":-1,"occupation_granted": True}),
            case("A152-not-triggered", {"lessons_returned_count":1,"players":4,"food":1}, {"use_card": True}, {"occupation_granted": False}),
            case("A152-no-food", {"lessons_returned_count":0,"players":4,"food":0}, {"use_card": True}, {"occupation_granted": False}),
            case("A152-decline", {"lessons_returned_count":0,"players":4,"food":1}, {"use_card": False}, {"food_delta":0,"occupation_granted": False}),
        ],
    },
    "A154": {
        "post": "played_area",
        "checked_on": "2026-12-15",
        "extra_references": [
            {
                "url": "https://agricola.cloudfree.jp/wp-content/uploads/A154.jpg",
                "language": "ja",
                "checked_on": "2026-12-15",
                "note": "Printed Paymaster card (4 players): food accumulation spaces, unlike A132's Sow trigger.",
            }
        ],
        "effects": [
            effect("after_worker_space",
                   [spend("grain", 1, source="owner_supply", target="other_player"),
                    points(1)],
                   cond=[cond("other_player_uses", spaces=["fishing", "traveling_players"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "When another player uses a food accumulation space, the owner may give that player 1 grain from supply for 1 bonus point.",
        "tests": [
            case("A154-normal", {"grain": 1}, {"other_player_uses": "fishing", "give": True},
                 {"grain_delta": -1, "other_grain_delta": 1, "points_delta": 1}),
            case("A154-traveling-players", {"grain": 2}, {"other_player_uses": "traveling_players", "give": True},
                 {"grain_delta": -1, "other_grain_delta": 1, "points_delta": 1}),
            case("A154-declined", {"grain": 1}, {"other_player_uses": "fishing", "give": False},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0}),
            case("A154-no-grain", {"grain": 0}, {"other_player_uses": "traveling_players"},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0}),
            case("A154-self", {"grain": 1}, {"owner_uses": "fishing"},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0}),
            case("A154-other-accumulation", {"grain": 1}, {"other_player_uses": "forest"},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0}),
            case("A154-food-without-accumulation", {"grain": 1}, {"other_player_uses": "day_laborer"},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0}),
            case("A154-meeting-place", {"grain": 1}, {"other_player_uses": "meeting_place"},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0}),
            case("A154-not-sow", {"grain": 1}, {"other_player_sows": True},
                 {"grain_delta": 0, "other_grain_delta": 0, "points_delta": 0},
                 notes="Sow is A132's trigger, not A154's."),
            case("A154-after-event-ordering", {"grain": 1},
                 {"other_player_uses": "fishing", "give": True,
                  "space_reward_collected_first": True},
                 {"grain_delta": -1, "other_grain_delta": 1, "points_delta": 1},
                 notes="snapshot: after_event: the space's own food is collected before the gift runs."),
            case("A154-every-use", {"grain": 2},
                 {"other_player_uses": "fishing", "give": True, "uses": 2},
                 {"grain_delta": -2, "other_grain_delta": 2, "points_delta": 2},
                 notes="frequency: every_use: each successive use grants once."),
        ],
    },
    "A156": {
        "post": 'played_area',
        "effects": [
            effect('after_worker_space',
                   [spend('food', 1, source='owner_supply', target='other_player'), {'operation': 'other', 'target': 'owner', 'params': {'kind': 'gain_from_common_stock', 'items_by_space': {'reed_bank': 'reed', 'western_quarry': 'stone', 'eastern_quarry': 'stone', 'sheep_market': 'sheep', 'pig_market': 'boar'}}}],
                   cond=[cond('other_player_uses', spaces=['reed_bank', 'western_quarry', 'eastern_quarry', 'sheep_market', 'pig_market'])],
                   optional=True, freq='every_use', dur='permanent', decision='owner'),
        ],
        "notes": 'Printed text (BGA reference): another player uses an accumulation space that holds reed (reed_bank), stone (western_quarry / eastern_quarry), sheep (sheep_market) or pig (pig_market); the owner may give that player 1 of their food, and then gains 1 of the same item from the common stock. Animals are placed per the standard housing path (pastures, stables, pet, overflow discarded) — the animal never enters the supply. Spec JSON spaces corrected from forest/clay_pit/reed_bank/quarry to the printed set; item source corrected from actor to common stock. Live dispatch presents the optional offer via a156_buyer_offer and resolves it through the /api/decision a156_accept response.',
        "tests": [
            case('A156-normal', {'food': 1}, {'other_player_uses': 'reed_bank', 'give': True}, {'food_delta': -1, 'other_food_delta': 1, 'reed_delta': 1}),
            case('A156-stone', {'food': 1}, {'other_player_uses': 'western_quarry', 'give': True}, {'food_delta': -1, 'other_food_delta': 1, 'stone_delta': 1}),
            case('A156-sheep', {'food': 1}, {'other_player_uses': 'sheep_market', 'give': True}, {'food_delta': -1, 'other_food_delta': 1, 'sheep_gained': 1}),
            case('A156-pig', {'food': 1}, {'other_player_uses': 'pig_market', 'give': True}, {'food_delta': -1, 'other_food_delta': 1, 'boar_gained': 1}),
            case('A156-declined', {'food': 1}, {'other_player_uses': 'reed_bank', 'give': False}, {'food_delta': 0, 'other_food_delta': 0, 'reed_delta': 0}),
            case('A156-no-food', {'food': 0}, {'other_player_uses': 'reed_bank', 'give': True}, {'food_delta': 0, 'other_food_delta': 0, 'reed_delta': 0}),
            case('A156-self', {'food': 1}, {'owner_uses': 'reed_bank'}, {'food_delta': 0, 'other_food_delta': 0, 'reed_delta': 0}),
            case('A156-not-scoped', {'food': 1}, {'other_player_uses': 'forest', 'give': True}, {'food_delta': 0, 'other_food_delta': 0, 'wood_delta': 0}, 'effect_only', 'Forest is a wood accumulation space, not in the printed scope.'),
            case('A156-every-use', {'food': 2}, {'other_player_uses': 'reed_bank', 'give': True, 'uses': 2}, {'food_delta': -2, 'other_food_delta': 2, 'reed_delta': 2}, 'effect_only', 'frequency: every_use — each successive use grants once.'),
        ],
    },
    "A157": {
        "post": "played_area",
        "effects": [
            effect("returning_home_phase", [gain("food", 1)],
                   cond=[cond("lessons_unoccupied_at_least", n=1)],
                   freq="every_round", dur="permanent"),
        ],
        "notes": "At the start of each returning-home phase: 1 food if at least one Lessons space is unoccupied.",
        "tests": [
            case("A157-normal", {"lessons_occupants": 2}, {"start_round": 5},
                 {"food_delta": 1}),
            case("A157-not-triggered", {"lessons_occupants": 0}, {"start_round": 5},
                 {"food_delta": 0}),
        ],
    },
    "A158": {
        "post": "played_area",
        "checked_on": "2026-12-23",
        "effects": [
            effect("after_worker_space",
                   [choice(options=[
                       {"kind": "exchange",
                        "give": [{"good": "grain", "amount": 1}],
                        "receive": [{"good": "food", "amount": 4}]},
                       {"kind": "exchange",
                        "give": [{"good": "sheep", "amount": 1}],
                        "receive": [{"good": "food", "amount": 5}]},
                       {"kind": "exchange",
                        "give": [{"good": "vegetable", "amount": 1}],
                        "receive": [{"good": "food", "amount": 7}]},
                   ])],
                   cond=[cond("other_player_uses", space="traveling_players")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Corrected to the printed text (ledger card_text; BGA wiki ?p=3267, "
                 "re-checked 2026-12-23): whenever another player uses the Traveling Players "
                 "(小劇場) accumulation space, the owner may exchange 1 wheat, sheep, or "
                 "vegetable for 4, 5, or 7 food. The earlier forest / 4-food-for-1-wood "
                 "reading had no printed basis and is dropped. Trigger and step vocabulary "
                 "follow the t_bcf3ae94 batch (after_worker_space + other_player_uses) and "
                 "the choice-of-exchange-options shape used by A142; the sheep comes from the "
                 "owner's farm animals, wheat and vegetable from their supply.",
        "tests": [
            case("A158-wheat", {"other_player_uses": "traveling_players", "grain": 1},
                 {"exchange": "grain"}, {"grain_delta": -1, "food_delta": 4}),
            case("A158-sheep", {"other_player_uses": "traveling_players", "sheep": 1},
                 {"exchange": "sheep"}, {"sheep_delta": -1, "food_delta": 5}),
            case("A158-vegetable", {"other_player_uses": "traveling_players", "vegetable": 1},
                 {"exchange": "vegetable"}, {"vegetable_delta": -1, "food_delta": 7}),
            case("A158-declined", {"other_player_uses": "traveling_players", "grain": 1},
                 {"exchange": None}, {"grain_delta": 0, "food_delta": 0},
                 notes="Optional (〜できる): declining is a choice, not a failure."),
            case("A158-missing-good", {"other_player_uses": "traveling_players", "sheep": 0},
                 {"exchange": "sheep"}, {"legal": False, "food_delta": 0},
                 notes="Without the chosen good the exchange refuses atomically."),
            case("A158-not-triggered", {"owner_uses": "traveling_players", "grain": 1},
                 {"exchange": "grain"}, {"grain_delta": 0, "food_delta": 0},
                 notes="The owner's own use does not trigger (ほかのプレイヤー)."),
            case("A158-other-space", {"other_player_uses": "forest", "grain": 1},
                 {"exchange": "grain"}, {"legal": False, "food_delta": 0},
                 notes="Only the 小劇場 (traveling_players) accumulation space triggers."),
        ],
    },
    "A159": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [spend("wood", 1, source="owner_supply", target="other_player"),
                    {'operation': 'other', 'target': 'owner', 'params': {'kind': 'gain_from_common_stock', 'food_by_space': {'fishing': 2, 'reed_bank': 3}}}],
                   cond=[cond("other_player_uses", spaces=["fishing", "reed_bank"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "Another player uses the Fishing (漁) or Reed Bank (葦原) accumulation space: the owner may hand that player 1 of their own wood and then takes 2 (Fishing) / 3 (Reed Bank) food from the common stock. Spaces corrected from fishing/clay_pit to fishing/reed_bank; the wood moves owner -> acting player (not the reverse, and not to the bank) and the food comes from the common stock to the owner. Wired as CardEffect::OtherPlayerInterruptCard { A159JoinerOfTheSea }: the owner's accept/decline decision is opened from worker-placement dispatch (dispatch_a159_joiner_offer).",
        "tests": [
            case("A159-fishing", {"other_player_uses": "fishing", "wood": 1}, {"trade": True},
                 {"wood_delta": -1, "other_wood_delta": 1, "food_delta": 2},
                 notes="Fishing pays 2 food from the common stock for the 1 wood handed to the acting player."),
            case("A159-reed", {"other_player_uses": "reed_bank", "wood": 1}, {"trade": True},
                 {"wood_delta": -1, "other_wood_delta": 1, "food_delta": 3},
                 notes="Reed Bank pays 3 food; the rate follows the used accumulation space."),
            case("A159-declined", {"other_player_uses": "fishing", "wood": 1}, {"trade": False},
                 {"wood_delta": 0, "other_wood_delta": 0, "food_delta": 0},
                 notes="Declining the printed 'may' changes nothing."),
            case("A159-self", {"owner_uses": "fishing", "wood": 1}, {"trade": True},
                 {"wood_delta": 0, "food_delta": 0},
                 notes="The owner's own Fishing use never triggers the effect."),
            case("A159-no-wood", {"other_player_uses": "fishing", "wood": 0}, {"trade": True},
                 {"wood_delta": 0, "other_wood_delta": 0, "food_delta": 0},
                 notes="Without 1 wood in the owner's supply nothing is handed over and no food is taken."),
        ],
    },
    "A161": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A161 entry: Each time you use an accumulation space for the same type of good already taken from another accumulation space that work phase, get 1 vegetable.",
            },
        ],
        "effects": [
            effect("after_worker_space", [gain("vegetable", 1)],
                   cond=[cond("worker_space_used", space="any_accumulation"),
                         cond("same_good_already_taken_this_work_phase")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Whenever the owner uses an accumulation space after already taking the same kind of goods from an accumulation space earlier in this work phase, gain 1 vegetable.",
        "implementation_status": "tested",
        "tests": [
            case("A161-normal", {"same_good_taken_before": True}, {"use_space": "copse"},
                 {"vegetable_delta": 1}, notes="A prior Forest wood accumulation was used earlier in the same work phase; the current Copse use grants one vegetable."),
            case("A161-not-triggered", {"same_good_taken_before": False},
                 {"use_space": "clay_pit"}, {"vegetable_delta": 0}, notes="No earlier clay accumulation was taken; a prior accumulation of another good would not qualify."),
            case("A161-different-good", {"same_good_taken_before": True, "prior_space": "forest"},
                 {"use_space": "clay_pit"}, {"vegetable_delta": 0}, notes="A prior wood accumulation does not match a clay accumulation use."),
            case("A161-non-accumulation-space",
                 {"same_good_taken_before": True, "prior_space": "forest"},
                 {"use_space": "grain_seeds"}, {"vegetable_delta": 0}, notes="Grain Seeds is not an accumulation space, so the prior cannot fire the trigger."),
            case("A161-first-use-no-trigger", {"same_good_taken_before": False},
                 {"use_space": "forest"}, {"vegetable_delta": 0}, notes="The first same-good accumulation use of a work phase never triggers."),
            case("A161-owner-only",
                 {"same_good_taken_before": False, "other_player_used_same_good": True},
                 {"use_space": "copse"}, {"vegetable_delta": 0}, notes="An opponent's earlier wood use is not part of the owner's work-phase history."),
            case("A161-work-phase-reset",
                 {"prior_work_phase_same_good": True, "same_good_taken_before": False},
                 {"use_space": "copse"}, {"vegetable_delta": 0}, notes="The history resets at the round boundary, so last round's uses do not carry over."),
            case("A161-before-play-no-grant",
                 {"card_in_play": False, "same_good_taken_before": True},
                 {"use_space": "copse"}, {"vegetable_delta": 0}, notes="Uses before A161 is played grant nothing at that moment."),
            case("A161-meeting-place-not-accumulation",
                 {"same_good_taken_before": True, "prior_space": "fishing"},
                 {"use_space": "meeting_place"}, {"vegetable_delta": 0}, notes="In the card game Meeting Place is not an accumulation space (Space::is_accumulation_space), so it can neither satisfy nor seed the trigger."),
            case("A161-second-pair-grants",
                 {"same_good_taken_before": True, "prior_space": "clay_pit"},
                 {"use_space": "hollow"}, {"vegetable_delta": 1}, notes="Every qualifying use of the work phase grants one vegetable, one clay pair after another."),
            case("A161-play-free-first-occupation", {"food": 0, "occupations_played": 0},
                 {"use_space": "lessons", "play": "A161"},
                 {"can_play": True, "food_delta": 0, "post_play": "played_area"},
                 scope="legal_play", notes="A161 prints no play cost and the first occupation at Lessons charges no fee."),
            case("A161-lesson-fee-unpaid-rejected", {"food": 0, "occupations_played": 1},
                 {"use_space": "lessons", "play": "occupation"},
                 {"play_rejected": True, "food_delta": 0}, scope="legal_play",
                 notes="The second occupation must pay the standard Lessons fee of 1 food; without it the play is rejected unchanged."),
        ],
    },
    "A162": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A162 entry: gap between Forest and Clay Pit when both are occupied gives 2 clay and 3 wood.",
            },
        ],
        "effects": [
            effect("passive", [special("combine_forest_and_clay_pit")],
                   freq="always", dur="permanent", snap="live_state"),
            effect("after_worker_space", [gain("clay", 2), gain("wood", 3)],
                   cond=[cond("worker_space_used", space="combined_forest_clay")],
                   freq="every_use", dur="permanent", order=1),
        ],
        "notes": "When both Forest and Clay Pit are occupied, may use the gap between them for 2 clay and 3 wood.",
        "tests": [
            case("A162-normal", {"forest_occupied": True, "clay_pit_occupied": True},
                 {"use_space": "combined_forest_clay"},
                 {"clay_delta": 2, "wood_delta": 3}),
            case("A162-not-triggered", {"card_played": True, "forest_occupied": False,
                                        "clay_pit_occupied": True},
                 {"use_space": "forest"}, {"extra_clay_delta": 0},
                 "effect_only",
                 "Normal Forest use does not trigger combined space bonus."),
        ],
    },
    "A163": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A163 entry: Resource Market with 1st/2nd/3rd/4th/5th person -> 1 wood/clay/reed/stone/stone.",
            },
        ],
        "effects": [
            effect("after_worker_space",
                   [gain(table("person_number", {"1": "wood", "2": "clay", "3": "reed",
                                                 "4": "stone", "5": "stone"}), 1)],
                   cond=[cond("worker_space_used", space="resource_market")],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Using Resource Market with 1st/2nd/3rd/4th/5th person grants 1 wood/clay/reed/stone/stone.",
        "tests": [
            case("A163-first", {"person_number": 1}, {"use_space": "resource_market"},
                 {"wood_delta": 1}),
            case("A163-second", {"person_number": 2}, {"use_space": "resource_market"},
                 {"clay_delta": 1}),
            case("A163-third", {"person_number": 3}, {"use_space": "resource_market"},
                 {"reed_delta": 1}),
            case("A163-fourth", {"person_number": 4}, {"use_space": "resource_market"},
                 {"stone_delta": 1}),
            case("A163-fifth", {"person_number": 5}, {"use_space": "resource_market"},
                 {"stone_delta": 1}),
            case("A163-not-resource-market", {"person_number": 2}, {"use_space": "forest"},
                 {"clay_delta": 0}, "effect_only",
                 "Using another action space does not trigger the Resource Market effect."),
            case("A163-sixth-person", {"person_number": 6}, {"use_space": "resource_market"},
                 {"wood_delta": 0, "clay_delta": 0, "reed_delta": 0, "stone_delta": 0},
                 "effect_only", "There is no printed reward tier after the 5th person."),
            case("A163-before-play", {"card_played": False, "person_number": 1},
                 {"use_space": "resource_market"}, {"wood_delta": 0}, "effect_only",
                 "A use before A163 is in play cannot grant its bonus."),
        ],
    },
    "A164": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A164 entry: Each time you take wood from an accumulation space, you can exchange 1 wood for 1 sheep; place the wood on the accumulation space.",
            },
        ],
        "effects": [
            effect("after_worker_space",
                   [exchange(give=[{"good": "wood", "amount": 1}],
                             receive=[{"good": "sheep", "amount": 1}],
                             return_to="accumulation_space")],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner",
                   notes="the exchanged wood stays on the accumulation space"),
        ],
        "notes": "When taking wood from an accumulation space, may exchange 1 wood for 1 sheep (wood placed on the accumulation space).",
        "implementation_status": "tested",
        "tests": [
            case("A164-normal", {"wood": 1}, {"use_space": "forest", "exchange": True},
                 {"wood_delta": 0, "sheep_delta": 1, "space_wood_delta": 1}),
            case("A164-declined", {"wood": 1}, {"use_space": "forest", "exchange": False},
                 {"wood_delta": 1, "sheep_delta": 0}),
        ],
    },
    "A165": {
        "post": "played_area",
        "effects": [
            effect("on_play", [gain("boar", 1)]),
            effect("round_end", [special("free_breeding_if_room")],
                   cond=[cond("round_in", values=[12])],
                   freq="once_per_game", dur="permanent", order=1),
        ],
        "notes": "Gain 1 wild boar on play (base ledger goods column: 猪); at the end of round 12 breed for free if there is room.",
        "implementation_status": "tested",
        "tests": [
            case("A165-normal", {"boar": 0, "food": 0, "empty_pasture": True},
                 {"play": "A165"}, {"boar_delta": 1, "food_delta": 0}),
            case("A165-breed", {"round": 12, "empty_pasture": True}, {"run_round": True},
                 {"breeding_granted": True}),
            case("A165-not-triggered", {"round": 11}, {"run_round": True},
                 {"breeding_granted": False}),
        ],
    },
    "A166": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A166 entry: Immediately before each harvest, you can buy 1 cattle for 4 food minus 1 food per pasture (min 0).",
            },
        ],
        "effects": [
            effect("harvest_start",
                   [spend("food", {"op": "max", "args": [0, {"op": "sub", "args": [4, count("pasture")]}]}),
                    gain("cattle", 1)],
                   optional=True, freq="every_harvest", dur="permanent", decision="owner",
                   notes="Buy 1 cattle for max(0, 4 - pasture count) food immediately before each harvest."),
        ],
        "notes": "Immediately before each harvest, may buy 1 cattle for 4 food minus 1 per pasture (min 0).",
        "tests": [
            case("A166-normal", {"pastures": 2, "food": 4}, {"trigger": "harvest_start", "buy": "cattle"},
                 {"food_delta": -2, "cattle_delta": 1}),
            case("A166-free", {"pastures": 4, "food": 0}, {"trigger": "harvest_start", "buy": "cattle"},
                 {"food_delta": 0, "cattle_delta": 1}),
        ],
    },
    "A167": {
        "implementation_status": "tested",
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A167 entry: Each time you build at least 1 wood/clay/stone room and at least 1 stable on the same turn, you also get 1 sheep/wild boar/cattle.",
            },
        ],
        "effects": [
            effect("after_worker_space",
                   [gain(table("house", {"wood": "sheep", "clay": "boar", "stone": "cattle"}), 1)],
                   cond=[cond("rooms_built_this_turn_at_least", n=1),
                         cond("stables_built_this_turn_at_least", n=1)],
                   freq="every_use", dur="permanent"),
        ],
        "notes": "Building 1+ wood/clay/stone room and 1+ stable on the same turn grants 1 sheep/wild boar/cattle.",
        "tests": [
            case('A167-wood', {'house': 'wood', 'wood': 10, 'reed': 5}, {'build_room': 1, 'build_stable': 1}, {'sheep_delta': 1, 'wood_delta': -7, 'reed_delta': -2}),
            case('A167-clay', {'house': 'clay', 'wood': 10, 'clay': 10, 'reed': 5}, {'build_room': 1, 'build_stable': 1}, {'boar_delta': 1, 'wood_delta': -2, 'clay_delta': -5, 'reed_delta': -2}),
            case('A167-stone', {'house': 'stone', 'wood': 10, 'stone': 10, 'reed': 5}, {'build_room': 1, 'build_stable': 1}, {'cattle_delta': 1, 'wood_delta': -2, 'stone_delta': -5, 'reed_delta': -2}),
            case('A167-no-room', {'house': 'wood'}, {'build_room': 0, 'build_stable': 1}, {'sheep_delta': 0}),
            case('A167-no-stable', {'house': 'wood'}, {'build_room': 1, 'build_stable': 0}, {'sheep_delta': 0}),
        ],
    },
    "A168": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 A168 entry: sheep/wild boar/cattle for 0/1/2 food.",
            },
        ],
        "effects": [
            effect("after_worker_space",
                   [spend("food", table("lessons_food", {"sheep": 0, "boar": 1, "cattle": 2})),
                    gain(table("lessons_animal", {"sheep": "sheep", "boar": "boar", "cattle": "cattle"}), 1)],
                   cond=[cond("worker_space_used", space="lessons")],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "4-player only. After each Lessons or 4p ExtraLessons use (not when playing A168 itself): may additionally buy 1 sheep/wild boar/cattle for 0/1/2 food.",
        "implementation_status": "tested",
        "tests": [
            case("A168-sheep", {"food": 0}, {"use_space": "lessons", "buy": "sheep"},
                 {"food_delta": 0, "sheep_delta": 1},
                 notes="With 0 food left after the Lessons fee, sheep costs 0 food."),
            case("A168-boar", {"food": 1}, {"use_space": "lessons", "buy": "boar"},
                 {"food_delta": -1, "boar_delta": 1},
                 notes="With 1 food left after the Lessons fee, wild boar costs 1 food."),
            case("A168-cattle", {"food": 2}, {"use_space": "lessons", "buy": "cattle"},
                 {"food_delta": -2, "cattle_delta": 1},
                 notes="With 2 food left after the Lessons fee, cattle costs 2 food."),
            case("A168-extra-lessons", {"food": 0}, {"use_space": "extra_lessons", "buy": "sheep"},
                 {"food_delta": 0, "sheep_delta": 1},
                 notes="On the 4-player board, ExtraLessons counts as a Lessons space."),
            case("A168-decline", {"food": 2}, {"use_space": "lessons", "buy": "none"},
                 {"food_delta": 0, "sheep_delta": 0, "boar_delta": 0, "cattle_delta": 0},
                 notes="The purchase is optional; declining or headless default changes nothing."),
            case("A168-unpayable-boar", {"food": 0}, {"use_space": "lessons", "buy": "boar"},
                 {"rejected": True, "food_delta": 0, "boar_delta": 0},
                 notes="Buying wild boar with 0 food fails and rolls back atomically."),
            case("A168-unpayable-cattle", {"food": 1}, {"use_space": "lessons", "buy": "cattle"},
                 {"rejected": True, "food_delta": 0, "cattle_delta": 0},
                 notes="Buying cattle with 1 food fails and rolls back atomically."),
            case("A168-pasture-plan", {"food": 1, "pet_occupied": True, "empty_pastures": 1},
                 {"use_space": "lessons", "buy": "sheep", "to_pasture": 0},
                 {"food_delta": 0, "sheep_delta": 1},
                 notes="Default pet placement fails atomically when full; explicit pasture plan succeeds."),
            case("A168-non-lessons-space", {"food": 5}, {"use_space": "day_laborer"},
                 {"triggered": False},
                 notes="Non-Lessons spaces never trigger A168."),
            case("A168-owner-only", {"food": 5, "actor": "other_player"},
                 {"use_space": "lessons"},
                 {"triggered": False},
                 notes="Another player using Lessons or ExtraLessons never triggers A168."),
            case("A168-self-play-no-trigger", {"food": 0, "card_in_hand": True},
                 {"use_space": "lessons", "play": "A168"},
                 {"triggered": False},
                 notes="Playing A168 itself on Lessons or ExtraLessons does not trigger its own offer."),
            case("A168-lessons-fee-before-offer", {"food": 1, "occupations_played": 1},
                 {"use_space": "lessons", "buy": "boar"},
                 {"rejected": True, "lessons_fee": 1},
                 notes="The Lessons occupation fee is paid before A168 fires, leaving 0 food for boar."),
            case("A168-every-use", {"food": 7, "empty_pastures": 2},
                 {"uses": ["extra_lessons", "lessons", "extra_lessons"]},
                 {"sheep_delta": 1, "boar_delta": 1, "cattle_delta": 1},
                 notes="No per-game limit; each later Lessons/ExtraLessons use triggers again."),
            case("A168-4p-only", {"players": [2, 3, 4]},
                 {"check_pool": True},
                 {"eligible_players": [4]},
                 notes="Excluded from 2- and 3-player pools; eligible only at 4 players."),
        ],
    },
    "B003": {
        "post": "left_neighbor_hand",
        "effects": [
            effect("on_play", [special("pick_random_from_hand", pool="occupation",
                                       sample_size=1, then="play_for_2_food_or_pass_left")],
                   decision="random",
                   notes="random selection; may pay 2 food to play it, or it goes to the left neighbour"),
        ],
        "notes": "Draw 1 random occupation; play it for 2 food or pass it left; the card also passes left.",
        "implementation_status": "tested",
        "tests": [
            case("B003-normal", {"hand_occupations": 4, "food": 2}, {"play": "B003", "pay": True},
                 {"food_delta": -2, "occupation_played": 1},
                 notes="The drawn occupation is played for the printed 2-food fee; the fee replaces that card's own play cost."),
            case("B003-pass", {"hand_occupations": 4, "food": 2}, {"play": "B003", "pay": False},
                 {"occupation_passed": True},
                 notes="Passing the drawn occupation to the left neighbour is not a play, so nothing is paid."),
            case("B003-voluntary-pass", {"hand_occupations": 1, "food": 7},
                 {"play": "B003", "pay": False},
                 {"food_delta": 0, "occupation_passed": True},
                 notes="The printed text offers a choice; an affordable fee does not force the play branch."),
            case("B003-fee-boundary", {"hand_occupations": 1, "food": 1},
                 {"play": "B003", "pay": "auto"},
                 {"food_delta": 0, "occupation_passed": True},
                 notes="1 food is one short of the printed fee, so the auto policy passes the drawn occupation without charging; with exactly 2 food the same policy pays."),
            case("B003-no-occupation", {"hand_occupations": 0, "food": 5},
                 {"play": "B003", "pay": "auto"},
                 {"food_delta": 0, "occupation_played": 0, "occupation_passed": False},
                 notes="No occupation in hand means no draw, no fee and no card for the left neighbour."),
            case("B003-draw-order", {"hand_occupations": 3, "food": 2},
                 {"play": "B003", "pay": True},
                 {"occupation_played": 1, "drawn": "id_sorted_first"},
                 notes="The printed draw is random; deterministic replay takes the ID-sorted first occupation of the hand (same policy as A003)."),
            case("B003-forbidden", {"hand_occupations": 1, "food": 5, "occupation_play_forbidden": True},
                 {"play": "B003", "pay": "auto"},
                 {"food_delta": 0, "occupation_passed": True},
                 notes="Under ForbidOccupationPlay the paid branch is unavailable, so the draw is passed unpaid."),
        ],
    },
    "B017": {
        "post": "played_area",
        "effects": [
            effect("after_worker_space",
                   [spend("wood", 2, return_to="accumulation_space"), plow(1)],
                   cond=[cond("worker_space_used", spaces=["forest", "copse", "grove"])],
                   optional=True, freq="every_use", dur="permanent", decision="owner"),
        ],
        "notes": "After a wood accumulation space: may pay 2 wood to plow 1 field; the wood stays there.",
        "implementation_status": "implemented",
        "tests": [
            case("B017-normal", {"wood": 2}, {"use_space": "forest", "use_card": True},
                 {"wood_delta": -2, "fields_delta": 1, "space_wood_delta": 2}),
            case("B017-declined", {"wood": 2}, {"use_space": "forest", "use_card": False},
                 {"wood_delta": 0}),
        ],
    },
    "B018": {
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_field_on_round_space",
                                       offset="per_building_resource")]),
            effect("round_start", [plow(1)],
                   cond=[cond("round_space_has_marker", kind="field_tile")],
                   freq="every_round", dur="permanent", order=1),
        ],
        "notes": "Place 1 field tile on the round (current + building resources); plow it at that round's start. "
                 "Prerequisites 職業2 and ストックに建設資材1 come from the ledger prerequisite column and "
                 "agricola.cloudfree.jp ?p=3239 (the same page the bga references cite); 建設資材 follows the "
                 "D022 労働許可証 reading (wood/clay/reed/stone combined count). Implemented 2026-12 in "
                 "src/cards/per_card/b018.rs; implementation_status stays in lockstep with the base ledger row.",
        "tests": [
            case("B018-normal", {"round": 3, "building_resources": 2}, {"play": "B018"},
                 {"marked_round": 5}),
            case("B018-round", {"current_round": 5, "marker": True}, {"start_round": 5},
                 {"fields_delta": 1}),
        ],
    },
    "B019": {
        "implementation_status": "implemented",
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_field_tiles_on_card", amount=2)]),
            effect("after_worker_space", [special("plow_extra_from_card", max=1)],
                   cond=[cond("worker_space_used", space="farmland")],
                   optional=True, freq="every_use", dur="permanent", order=1,
                   decision="owner"),
        ],
        "notes": "Requires 1 occupation (Lookout Revised Edition Appendix p. 3). After Farmland, optionally plow one extra field; each successful placement spends one of the two field tiles on the card.",
        "tests": [
            case("B019-normal", {"card_fields": 2}, {"use_space": "farmland", "use_card": True},
                 {"fields_delta": 1, "card_fields": 1}),
            case("B019-exhausted", {"card_fields": 0}, {"use_space": "farmland", "use_card": True},
                 {"fields_delta": 0}),
        ],
    },
    "B020": {
        "post": "played_area",
        "checked_on": "2026-12-04",
        "extra_references": [
            {
                "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                "language": "en",
                "checked_on": "2026-12-04",
                "note": "Unofficial Compendium v4.1 B020 entry: At the start of that round, you can plow the field (optional).",
            },
        ],
        "effects": [
            effect("on_play", [special("place_on_round_spaces", marker_kind="field_tile", offsets=[7, 8, 9])]),
            effect("round_start", [plow(1)],
                   cond=[cond("round_space_has_marker", kind="field_tile")],
                   optional=True, freq="every_round", dur="permanent", order=1, decision="owner"),
        ],
        "notes": "Place 1 field tile on rounds +7/+8/+9; plow it at each marked round's start.",
        "implementation_status": "in_progress",
        "tests": [
            case("B020-normal", {"round": 2}, {"play": "B020"}, {"marked_rounds": [9, 10, 11]}),
            case("B020-round", {"current_round": 9, "marker": True}, {"start_round": 9},
                 {"fields_delta": 1}),
        ],
    },
    "B021": {
        "implementation_status": "in_progress",
        "status": "needs_resolution",
        "unresolved": [
            "Formal replay/coverage validation of all registered runtime stock sources remains pending.",
        ],
        "post": "played_area",
        "effects": [
            effect("on_play", [special("place_food_on_card", amount=4)]),
            effect("after_good_gain", [gain("food", 1, source="card")],
                   cond=[cond("acquired_good", good="grain", n=1)],
                   freq="every_use", dur="permanent", order=1),
            effect("after_good_gain", [action("family_growth", without_room=True)],
                   cond=[cond("acquired_good", good="grain", n=1),
                         cond("card_food_just_emptied", **{"from": 1, "to": 0})],
                   freq="once_per_game", dur="permanent", order=2),
        ],
        "notes": "On play put 4 food on this card. For each acquisition of at least one grain into personal stock, take one food from the card, not one per grain. When the last food is removed, grow the family without needing room. Seed payment alone is not an acquisition.",
        "tests": [
            case("B021-normal", {"occupations": 1, "wood": 3}, {"play": "B021"},
                 {"food_on_card": 4, "wood_delta": -3}),
            case("B021-prerequisite", {"occupations": 0, "wood": 3}, {"play": "B021"},
                 {"play_rejected": True, "wood_delta": 0}),
            case("B021-gain", {"food_on_card": 4, "grain": 0},
                 {"gain_grain": 3, "acquisitions": 1},
                 {"food_on_card": 3, "food_delta": 1}),
            case("B021-family", {"food_on_card": 1, "family": 2},
                 {"gain_grain": 1, "acquisitions": 1},
                 {"food_on_card": 0, "food_delta": 1, "family_growth_granted": True}),
            case("B021-spend", {"food_on_card": 4, "grain": 1}, {"sow_grain": 1},
                 {"food_on_card": 4, "food_delta": 0, "family_growth_granted": False}),
        ],
    },
        "C023": {
            "post": "played_area",
            "effects": [
                effect("passive",
                       [special("use_two_spaces_one_person",
                               spaces=["day_laborer", "lessons"],
                               order="listed",
                               requires_both_unoccupied=True)],
                       freq="always", dur="permanent", snap="live_state",
                       notes="With Day Laborer and adjacent Lessons both unoccupied, one person may use both spaces in order; both then count as occupied.")
            ],
            "notes": "Cost: free. Prerequisite: must not have played any occupation (wiki: 職業を出していない). Encoded as occupation_count n=0. Effect: when Day Laborer and adjacent Lessons are both unoccupied, one person may use both spaces in order; both count as occupied. Verified via BGA Wiki (wiki_verified - simple card with established occupation_count predicate). Source: https://agricola.cloudfree.jp/?p=3066 (ja, 2026-11-16). 条件：職業を出していない。コスト：なし。効果：アクションスペース「日雇い労働者」とその隣の「授業」が両方とも未占有の場合、人物1人で両方をこの順で使用できる。プレイエリアに残る。 Implemented (Issue #3599) as the JobContract passive + ConstructionPayment::JobContractUseLessons wrapper on the B150/A129 two-space commit path: Day Laborer resolves first, then the same person (DualSpaceKeepOccupied, origin not vacated) uses Lessons; the wrapper is optional, so a plain Day Laborer use leaving Lessons free stays legal. Non-official corroboration that both spaces remain occupied after the dual use: BoardGameGeek thread 3246947 (2024-02-14, thread author + Firnefex; no official ruling found). Interactions with the unimplemented C022/B152 movement cards raised there are deferred to those cards' own issues.",
            "tests": [
                case("C023-normal", {"day_laborer_free": True, "lessons_free": True}, {"place_person": ["day_laborer", "lessons"]},
                     {"food_delta": 1, "lessons_used": True, "spaces_occupied": 2}),
                case("C023-lessons-taken", {"day_laborer_free": True, "lessons_free": False}, {"place_person": "day_laborer"},
                     {"lessons_used": False, "spaces_occupied": 1},
                     notes="Lessons occupied by another player blocks the double use."),
                case("C023-prerequisite", {"occupations_played": 0}, {"play": "C023"},
                     {"play_allowed": True},
                     notes="Playable only while no occupation has been played."),
            ],
            "status": "bga_checked",
            "unresolved": [],
        },
        "C029": {
            "post": "played_area",
            "checked_on": "2026-12-04",
            "extra_references": [
                {
                    "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                    "language": "en",
                    "checked_on": "2026-12-04",
                    "note": "Unofficial Compendium v4.1 C029 entry: all other players get 1 food each.",
                },
            ],
            "effects": [
                effect("harvest_field_phase",
                       [spend("grain", 1),
                        points(2),
                        {"operation": "gain_resource", "target": "all_other_players",
                         "params": {"good": "food", "amount": 1}}],
                       optional=True, freq="every_harvest", dur="permanent",
                       decision="owner",
                       notes="At each field phase end: pay 1 grain for 2 bonus points; each other player then gains 1 food.")
            ],
            "notes": "Cost: 2 wood. Prerequisite: no grain in stock (wiki: ストックに小麦なし). Encoded as resource_count grain n=0. Effect: each harvest field phase end, optionally pay 1 grain for 2 bonus points; each other player gains 1 food. Verified via BGA Wiki (wiki_verified - simple card with established resource_count predicate). Source: https://agricola.cloudfree.jp/?p=3060 (ja, 2026-11-16). 条件：ストックに小麦なし。コスト：2木。効果：各収穫の畑フェイズ終了時、ストックから小麦1を支払ってボーナス2点を得られる。他のプレイヤーはそれぞれ食料1を得る。プレイエリアに残る。",
            "tests": [
                case("C029-normal", {"grain": 1}, {"field_phase_end": True, "pay_grain": 1},
                     {"points_delta": 2, "grain_delta": -1, "other_players_food_delta_each": 1}),
                case("C029-declined", {"grain": 1}, {"field_phase_end": True},
                     {"points_delta": 0, "grain_delta": 0, "other_players_food_delta_each": 0}),
                case("C029-no-grain", {"grain": 0}, {"field_phase_end": True, "pay_grain": 1},
                     {"points_delta": 0},
                     notes="No grain means no exchange; the 'no grain at play' gate is separate."),
                case("C029-prerequisite", {"grain": 0}, {"play": "C029"},
                     {"play_allowed": True},
                     notes="The card is only playable while the stock holds no grain."),
            ],
            "status": "bga_checked",
            "unresolved": [],
        },
        "C051": {
            "post": "played_area",
            "checked_on": "2026-12-27",
            "extra_references": [
                {
                    "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                    "language": "en",
                    "checked_on": "2026-12-13",
                    "note": "Unofficial Compendium v4.1 C051 entry: other player must first pay 1 food before using Fishing; then place 2 food on Fishing in that round's returning home phase",
                },
                {
                    "url": "https://br.boardgamearena.com/bug?id=55062",
                    "language": "en",
                    "checked_on": "2026-12-13",
                    "note": "BGA Bug #55062 (developer Tisaac reply): the 2 food placed on Fishing in the returning home phase comes from the general supply, not from any player",
                },
            ],
            "effects": [
                effect("before_worker_space",
                       [special("tax_space_use",
                                space="fishing",
                                payer="acting_player",
                                recipient="owner",
                                payment_good="food",
                                payment_amount=1,
                                if_cannot_pay="illegal")],
                       cond=[cond("worker_space_used", space="fishing"),
                             cond("other_player_only")],
                       freq="every_use", dur="permanent", snap="before_event", order=0,
                       notes="Each time another player uses the Fishing accumulation space, they must first pay the owner 1 food (if they cannot pay, they cannot use Fishing). Owner's own use of Fishing is not taxed."),
                effect("returning_home_phase",
                       [{"operation": "other", "target": "board", "params": {
                           "kind": "add_good_to_accumulation",
                           "space": "fishing",
                           "good": "food",
                           "amount": 2,
                           "source": "general_supply",
                       }}],
                       cond=[cond("raw_text", text="another player used Fishing and paid the C051 toll in this round")],
                       freq="once_per_round", dur="permanent", snap="after_event", order=1,
                       notes="In the returning home phase of a round in which another player used Fishing, place 2 food from the general supply onto Fishing (confirmed by BGA Bug #55062 developer reply)."),
            ],
            "notes": "Implemented in src/cards/per_card/c051.rs (Issue #3718, accepted 2026-12-27): non-owner must pay owner 1 food before using Fishing, cannot use it if unable to pay, and 2 food from the general supply is placed on Fishing in the returning-home phase when the toll was paid that round. Owner use triggers neither toll nor refill. Rule semantics: Compendium v4.1, BGA Wiki https://agricola.cloudfree.jp/?p=3038, BGA Bug #55062 developer reply; printed text is in the ledger row.",
            "tests": [
                case("C051-normal", {"food_owner": 0, "food_other": 3, "fishing_food": 2}, {"other_player_uses": "fishing"},
                     {"food_owner_delta": 1, "food_other_delta": 1, "toll_paid_this_round": True},
                     notes="Other player pays 1 food to owner before taking the 2 accumulated food from Fishing (net +1 food for other player, +1 food for owner)."),
                case("C051-refill", {"fishing_food": 0, "toll_paid_this_round": True}, {"run_returning_home_phase": True},
                     {"fishing_food": 2, "refill_source": "general_supply"},
                     notes="In the returning home phase of the round when another player paid the Fishing toll, 2 food from the general supply is placed on Fishing (BGA Bug #55062)."),
                case("C051-owner-uses-fishing", {"food_owner": 0, "fishing_food": 2}, {"owner_uses": "fishing", "run_returning_home_phase": True},
                     {"food_owner_delta": 2, "fishing_food": 0},
                     notes="Owner using Fishing pays no toll and does not trigger the returning-home refill."),
                case("C051-cannot-pay-blocked", {"food_owner": 0, "food_other": 0, "fishing_food": 3}, {"other_player_uses": "fishing"},
                     {"action_allowed": False}, scope="legal_play",
                     notes="Another player with 0 food (and no pre-use conversion) cannot pay the 1 food upfront toll and cannot use Fishing."),
                case("C051-not-triggered", {"food_owner": 0, "food_other": 3}, {"other_player_uses": "reed_bank"},
                     {"food_owner_delta": 0}),
            ],
            "status": "bga_checked",
            "unresolved": [],
        },
        "C052": {
                    "post": "played_area",
                    "checked_on": "2026-12-04",
                    "extra_references": [
                        {
                            "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                            "language": "en",
                            "checked_on": "2026-12-04",
                            "note": "Unofficial Compendium v4.1 C052 entry: Req cooking improvement (Fireplace OR Cooking Hearth); owner only (no any_player).",
                        },
                    ],
                    "effects": [
                        effect("after_worker_space",
                               [gain("food", per(count("new_boar_gained"), 1))],
                               cond=[cond("worker_space_used", space="pig_market")],
                               freq="every_use", dur="permanent",
                               notes="For each new wild boar gained from the effect of an action space, also gain 1 food (modeled on the pig_market space; per-boar vs per-use granularity noted).")
                    ],
                    "notes": "Cost: 1 reed. Printed points: 1. Prerequisite: must have a cooking improvement (wiki: 鍋の進歩 = fireplace or cooking hearth). Encoded as two separate has_improvement prerequisites (fireplace, cooking_hearth). Effect: for each new wild boar gained from an action space effect, gain 1 food. Per-boar granularity confirmed (wiki: 新しい猪ごとに). Source limited to pig_market space in model; source text says 'action space effect' generally. Verified via BGA Wiki (wiki_literature - predicate scope limitation). Source: https://agricola.cloudfree.jp/?p=3037 (ja, 2026-11-16). 条件：鍋の進歩（かまど/調理場）。コスト：1葦。勝利点：1。効果：アクションスペースの効果により得た新しい猪ごとに食料1も得る。プレイエリアに残る。",
                    "tests": [
                        case("C052-normal", {"food": 0, "boar": 0}, {"use_space": "pig_market"},
                             {"food_delta": 1}),
                        case("C052-two-boars", {"food": 0, "boar": 0}, {"boars_gained": 2, "use_space": "pig_market"},
                             {"food_delta": 2}),
                        case("C052-not-triggered", {"food": 0, "boar": 0}, {"use_space": "cattle_market"},
                             {"food_delta": 0}),
                    ],
                    "status": "bga_checked",
                    "unresolved": [],
                },
        "C053": {
            "post": "played_area",
            "checked_on": "2026-12-28",
            "extra_references": [
                {
                    "url": "https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1",
                    "language": "en",
                    "checked_on": "2026-12-13",
                    "note": "Unofficial Compendium v4.1 (Fireplace, Cooking Hearth, Oriental Fireplace A060 entries): baking bread and converting other goods to food at the same time on a cooking improvement is permitted to activate Gypsy's Crock C053",
                },
                {
                    "url": "https://lv.boardgamearena.com/bug?id=168989",
                    "language": "en",
                    "checked_on": "2026-12-13",
                    "note": "BGA Bug #168989 (circumstantial): simultaneous cooking of newly acquired animals and supply vegetables with Gypsy's Crock",
                },
                {
                    "url": "http://play-agricola.com/Agricola/HowTo/agricola-comp-v7.1.pdf",
                    "language": "en",
                    "checked_on": "2026-12-25",
                    "note": "Unofficial Compendium v7.1 (Fireplace and Gypsy's Crock E19 entries; unofficial, used only as a cross-check against the printed text): converting 4 goods at once grants 2 additional food (6 goods -> 3), goods includes animals, baking bread counts as converting goods, and using two different improvements at the same time also activates the card",
                },
            ],
            "effects": [
                effect("after_cooking_conversion",
                       [gain("food", 1)],
                       cond=[cond("cooking_conversion_goods", n=2, source="cooking_improvement")],
                       freq="every_use", dur="permanent",
                       notes="Each time you use a cooking improvement (bowl icon: Fireplace, Cooking Hearth, or minor cooking improvement such as Oriental Fireplace A060) to convert 2 goods into food at the same time, gain 1 additional food. Compendium v4.1 confirms baking bread and converting another good on the same cooking improvement simultaneously counts.")
            ],
            "notes": "Core semantics clarified (2026-12-13, Compendium v4.1 + BGA Wiki): Cost 2 clay, 1 VP, no prerequisite. Applies to any cooking improvement (bowl icon). Compendium v4.1 confirms you may bake bread and convert another good on a cooking improvement at the same time to activate C053. Batching ruling approved by the user on 2026-12-27: conversions using a cooking improvement count the same turn as one batch, and all conversions during a harvest feeding phase count as one batch. Batches of 4+ goods grant floor(n/2) additional food (4 goods -> 2, 5 goods -> 2). Implementation (2026-12-25): engine-level grant wired D056/B029-style (definition effects stay empty; apply_gypsy_crock_bonus fired from the anytime cook/crop conversions, market-cook accommodation, animal play-cost cooking, cooking-improvement baking, and as one batch in harvest feeding); tests/c053_gypsy_crock.rs pins the routes. Same-turn aggregation (2026-12-28): cooking conversions within a work turn accumulate in Player.special_ops.c053_cooking_goods_this_turn and grant only the incremental pair bonus; the accumulator resets at turn and pre-harvest boundaries. Previous note retained: Cost: 2 clay. Printed points: 1. Source: https://agricola.cloudfree.jp/?p=3036 (ja, 2026-11-16). 条件なし。コスト：2粘土（台帳準拠、Wikiは2レンガと表記）。勝利点：1。効果：鍋進歩を使って品物2つを同時に食料に変えるたび、追加で食料1を得る。プレイエリアに残る。",
            "tests": [
                case("C053-normal", {"food": 4, "cooking_improvement": "fireplace_2"}, {"cook_simultaneous": {"goods_count": 2}},
                     {"bonus_food_delta": 1},
                     notes="Converting 2 goods simultaneously via a cooking improvement grants +1 bonus food."),
                case("C053-one-good", {"food": 4, "cooking_improvement": "fireplace_2"}, {"cook_simultaneous": {"goods_count": 1}},
                     {"bonus_food_delta": 0},
                     notes="Converting only 1 good at a time does not trigger Gypsy's Crock."),
                case("C053-bake-plus-cook", {"food": 0, "grain": 1, "vegetable": 1, "cooking_improvement": "fireplace_2"},
                     {"bake_and_cook_simultaneous": {"grain": 1, "vegetable": 1}},
                     {"bonus_food_delta": 1},
                     notes="Compendium v4.1: baking bread and converting another good to food at the same time on a cooking improvement activates Gypsy's Crock."),
                case("C053-same-turn-batch", {"food": 0, "sheep": 2, "cooking_improvement": "fireplace_2"},
                     {"two_separate_cook_actions": {"goods_count_each": 1}},
                     {"bonus_food_delta": 1},
                     notes="Two separate single-good cooking uses in the same turn form one batch and grant 1 additional food."),
                case("C053-timing-pending", {"food": 4}, {"cook": 2},
                     {"review_status": "bga_checked"},
                     notes="Review status synced to bga_checked after the 2026-12-27 batching ruling."),
            ],
            "status": "bga_checked",
            "unresolved": [],
        },
    }


def parse_cost(raw: str):
    if raw == "unknown":
        return None
    if raw in ("none", ""):
        return []
    entries = []
    for part in raw.split(";"):
        good, amount = part.split(":")
        entries.append({"good": good, "amount": int(amount)})
    return entries



# V08/V04 cost specifications. This generator records the data contract only;
# Rust implementation and executable regression tests are tracked separately.
COST_SPEC_NOTE = (
    "V08/V04 cost_expr is the BGA-listed alternative/choice cost formalized for this "
    "spec; no official resource cost is claimed. This non-Rust-only change includes no "
    "engine code or executable card tests."
)
ANIMALS = {"sheep", "boar", "cattle"}


def good_cost(good, amount):
    """Build an item cost; sheep/wild boar/cattle use the animal payment kind."""
    if good in ANIMALS:
        return {"type": "item", "item": {"kind": "animal", "animal": good, "amount": amount}}
    return {"type": "item", "item": {"kind": "good", "good": good, "amount": amount}}


def all_of(*items):
    return {"type": "all_of", "items": list(items)}


def one_of(*options):
    return {"type": "one_of", "options": list(options)}


# Cards without a generator table entry keep their committed review block and are
# not rebuilt here; their cost_expr is covered by the contract validator tests.
COST_EXPR_ONLY = {
    "A060",
    "A064",
    "B036",
    "B044",
    "B046",
    "C040",
    "C044",
    "C056",
    "C060",
    "C062",
    "C065",
    "D013",
    "D059",
    "D074",
    "D080",
    "D088",
    "D102",
    "D113",
    "D119",
    "E002",
    "E021",
    "E030",
    "E047",
    "E060",
    "E063",
    "E064",
    "E106",
}


def update_cost_spec(card_id, cost_expr, status="needs_resolution", unresolved=None, notes=None):
    """Record a V08/V04 cost without touching the printed base cost or effects."""
    if status == "bga_checked" and unresolved:
        raise ValueError(f"{card_id}: bga_checked cards cannot keep unresolved fields")
    if card_id not in CARDS:
        if card_id not in COST_EXPR_ONLY:
            raise KeyError(f"{card_id}: no generator entry and not declared cost-only")
        return
    entry = CARDS[card_id]
    entry["cost_expr"] = cost_expr
    if "status" not in entry:
        # Keep an existing generator review block as authored; otherwise take ours.
        entry["status"] = status
        entry["unresolved"] = [] if status == "bga_checked" else list(unresolved or [])
        entry["notes"] = notes


UNRESOLVED_ALT_COST = "play.cost_expr: the wiki reports only the alternative/choice cost, so the printed base resource cost is unknown"


update_cost_spec(
    "A004",
    one_of(good_cost("food", 2), good_cost("grain", 1)),
    unresolved=[UNRESOLVED_ALT_COST],
    notes="Cost: 2 food / 1 grain (alternative, from the third-party wiki list). Gain 1 wood per room; "
    "if rooms exceed people, gain 1 extra wood; pass left.",
)
update_cost_spec(
    "A009",
    good_cost("sheep", 1),
    unresolved=[UNRESOLVED_ALT_COST],
    notes="One sheep is consumed by the sheep-for-cattle exchange (recorded as its alternative payment, not as an additional second charge); pass the card left.",
)
update_cost_spec(
    "A020",
    {
        "type": "by_round",
        "bands": [
            {"min_round": 1, "max_round": 3, "cost": good_cost("grain", 1)},
            {"min_round": 4, "max_round": 5, "cost": all_of(good_cost("grain", 1), good_cost("food", 1))},
        ],
    },
    unresolved=[
        "play.cost: the base ledger has cost=unknown. Keep the fixed cost null; the round-specific "
        "payments are recorded in play.cost_expr (by_round)."
    ],
    notes="Playable only in rounds 1-5. Pay 1 grain in rounds 1-3 or 1 grain and 1 food in rounds 4-5. "
          "Immediately plow up to 2 fields.",
)
update_cost_spec(
    "C054",
    {"type": "item", "item": {"kind": "return_stable", "amount": 1}},
    notes="Cost: return 1 stable from your supply (wiki: あなたのサプライの厩ひとつ), recorded as "
    "play.cost_expr return_stable. Effect: after each harvest's field phase, optionally exchange 1 grain + "
    "1 fence (both from supply) for 5 food. Implemented in src/cards/per_card/c054.rs with "
    "SpendResourceTrigger::HarvestFieldPhase and fence_cost. "
    "Source: https://agricola.cloudfree.jp/?p=3035 (ja, 2026-11-16).",
)
update_cost_spec(
    "D083",
    one_of(good_cost("food", 2), good_cost("grain", 1)),
    unresolved=[UNRESOLVED_ALT_COST],
    notes="Cost: 2 food / 1 grain (alternative, from the third-party wiki list). "
    "Each Fencing action also gives 1 wild boar.",
)
update_cost_spec(
    "E048",
    all_of(good_cost("wood", 2), good_cost("clay", 2)),
    unresolved=[UNRESOLVED_ALT_COST],
    notes="Cost: 2 wood + 2 clay (alternative, from the third-party wiki list). "
    "Feeding phase: 1 food in a clay house, 2 in a stone house.",
)
CARDS["E048"]["implementation_status"] = "tested"


# C056's committed spec was re-reviewed in Batch C3-1 (2026-12-14); its review
# block is authored directly in CARDS["C056"] above.


# C087 source research and test contracts from PR #1167.
CARDS["C087"].update({'checked_on': '2026-12-13',
 'extra_references': [{'url': 'https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1',
                       'language': 'en',
                       'checked_on': '2026-12-13',
                       'note': 'Unofficial Compendium v4.1 (p.33, C087 Mason): confirms stone room on '
                               'card and free anytime placement once owner has a stone house with at '
                               'least 4 rooms'},
                      {'url': 'https://www.lookout-spiele.de/upload/en_agricolare.html_Rules_Agricola-RE_EN.pdf',
                       'language': 'en',
                       'checked_on': '2026-12-13',
                       'note': 'Lookout 2016 Official Rules (pp.7-8): standard room placement requires '
                               'an unused farmyard space orthogonally adjacent to an existing room'},
                      {'url': 'https://br.boardgamearena.com/bug?id=111642',
                       'language': 'en',
                       'checked_on': '2026-12-13',
                       'note': 'BGA bug #111642 (marked not a bug by developer): confirms both stone '
                               'house and at least 4 rooms are required before placing the stored stone '
                               'room'}],
 'notes': 'Rule semantics resolved via Compendium v4.1, Lookout Official Rules (pp.7-8), BGA wiki '
          '(?p=3002), and BGA bug #111642: on play, place 1 stone room on this card; once the owner '
          'lives in a stone house with 4 or more rooms, they may add that stone room at any time (once '
          'per game, optional) to an orthogonally adjacent unused farmyard space without paying '
          'building resources. Implemented in src/cards/per_card/c087.rs as CardEffect::Anytime '
          'with AnytimeActionKind::BuildRoomWithoutPerson { minimum_rooms: 4, stone_only: true } '
          '(OncePerGame, hard commit, own-turn before/after work windows), reusing the shared anytime '
          'foundation; tests cover C087-normal, C087-under-4-rooms-blocked and C087-once-only. The '
          'any-time window beyond the owner own turn remains the shared V10 boundary tracked like D087.',
 'unresolved': [],
 'tests': [{'id': 'C087-normal',
            'scope': 'effect_only',
            'setup': {'occupation_in_play': ['C087'],
                      'stone_room_on_card': 1,
                      'house': 'stone',
                      'rooms': 4,
                      'adjacent_unused_space': True,
                      'stone': 0,
                      'reed': 0},
            'action': {'use_card_anytime': 'C087'},
            'expected': {'rooms_delta': 1, 'stone_room_on_card': 0, 'stone_delta': 0, 'reed_delta': 0},
            'notes': 'With a stone house of at least 4 rooms and an orthogonally adjacent unused '
                     'farmyard space, the owner can add the stored stone room at any time without '
                     'paying building resources.'},
           {'id': 'C087-under-4-rooms-blocked',
            'scope': 'legal_play',
            'setup': {'occupation_in_play': ['C087'],
                      'stone_room_on_card': 1,
                      'house': 'stone',
                      'rooms': 3,
                      'adjacent_unused_space': True},
            'action': {'use_card_anytime': 'C087'},
            'expected': {'legal': False},
            'notes': 'Having a stone house with fewer than 4 rooms (or a non-stone house with 4+ rooms) '
                     'does not unlock adding the stored stone room.'},
           {'id': 'C087-once-only',
            'scope': 'legal_play',
            'setup': {'occupation_in_play': ['C087'],
                      'stone_room_on_card': 0,
                      'house': 'stone',
                      'rooms': 5,
                      'adjacent_unused_space': True},
            'action': {'use_card_anytime': 'C087'},
            'expected': {'legal': False},
            'notes': 'Only 1 stone room is placed on the card on play; once built, the card cannot be '
                     'activated again.'}]})


def build_spec(row: dict) -> dict:
    card_id = row["card_id"]
    entry = CARDS[card_id]
    checked_on = entry.get("checked_on", CHECKED_ON)
    play = {
        "action": row["action"],
        "cost": parse_cost(row["cost"]),
        "prerequisites": PREREQ.get(card_id, []),
        "printed_points": None if row["printed_points"] == "unknown" else int(row["printed_points"]),
    }
    if row["cost_alternative"] not in ("none", "", "unknown"):
        play["alternative_cost_notes"] = row["cost_alternative"]
    if "cost" in entry:
        # The base ledger keeps cost=unknown for V08 cards; play.cost stays null there.
        play["cost"] = entry["cost"]
    if "cost_expr" in entry:
        play["cost_expr"] = entry["cost_expr"]
    tests = entry["tests"]
    review = {
        "status": entry.get("status", "bga_checked"),
        "unresolved_fields": entry.get("unresolved", []),
        "test_case_ids": [c["id"] for c in tests],
        "checked_by": entry.get("checked_by", "AI source comparison"),
        "checked_on": checked_on,
        # implementation_status の正本は台帳。同期は scripts/sync_card_ledger.py が担う。
        "implementation_status": row.get("implementation_status", "not_started"),
        "web_test_status": row.get("web_test_status", "not_run"),
        "simulator_test_status": row.get("simulator_test_status", "not_run"),
        "notes": entry["notes"],
    }
    spec = {
        "schema_version": 1,
        "card_id": card_id,
        "identity": {
            "kind": row["kind"],
            "name_ja": row["name_ja"],
            "name_en": row["name_en"] or None,
        },
        "bga": {
            "listed": row["bga_listed"],
            "playable": row["bga_playable"],
            "ban_status": row["ban"],
            "base_2016": row["base_2016"],
            "eligibility": {
                "2": row["eligible_2"],
                "3": row["eligible_3"],
                "4": row["eligible_4"],
            },
            "references": [
                {
                    "url": row["source_url"],
                    "language": "ja",
                    "checked_on": checked_on,
                    "note": "third-party BGA wiki card page; cost, prerequisite, points and effect",
                },
                {
                    "url": EN_LIST,
                    "language": "en",
                    "checked_on": checked_on,
                    "note": "English list page row used to cross-check the card id and name",
                },
            ] + entry.get("extra_references", []),
        },
        "play": play,
        "effects": entry["effects"],
        "post_play": {
            "destination": entry["post"],
            **({"notes": entry["post_notes"]} if entry.get("post_notes") else {}),
        },
        "review": review,
    }
    return spec



def rust_scenario_migrated_cards() -> set[str]:
    """Card IDs whose test JSON contract is retired.

    2026-12-29: Rust scenario migration no longer retires the JSON contract;
    every card keeps its ``data/bga-card-tests/<ID>.json`` alongside the
    executable Rust scenario tests so the spec ``review.test_case_ids`` have a
    concrete contract record again.  Kept as a function because the builder
    test reads this set.
    """
    return set()


def build_tests(row: dict) -> dict:
    entry = CARDS[row["card_id"]]
    return {
        "schema_version": 1,
        "card_id": row["card_id"],
        "cases": entry["tests"],
    }


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--cards", default="")
    parser.add_argument("--force", action="store_true")
    args = parser.parse_args(argv[1:])
    only = {c.strip() for c in args.cards.split(",") if c.strip()}
    with BASE.open(encoding="utf-8-sig", newline="") as handle:
        rows = {row["card_id"]: row for row in csv.DictReader(handle)}
    migrated = rust_scenario_migrated_cards()
    written = 0
    skipped = []
    for card_id in sorted(CARDS):
        if only and card_id not in only:
            continue
        row = rows.get(card_id)
        if row is None:
            print(f"{card_id}: missing from the base ledger", file=sys.stderr)
            return 1
        spec_path = SPECS / f"{card_id}.json"
        test_path = TESTS / f"{card_id}.json"
        if not args.force and (spec_path.exists() or test_path.exists()):
            skipped.append(card_id)
            continue
        SPECS.mkdir(parents=True, exist_ok=True)
        TESTS.mkdir(parents=True, exist_ok=True)
        spec_path.write_text(
            json.dumps(build_spec(row), ensure_ascii=False, indent=2) + "\n",
            encoding="utf-8",
        )
        if card_id not in migrated:
            test_path.write_text(
                json.dumps(build_tests(row), ensure_ascii=False, indent=2) + "\n",
                encoding="utf-8",
            )
        written += 1
    print(json.dumps({"written": written, "skipped": skipped}, ensure_ascii=False))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
