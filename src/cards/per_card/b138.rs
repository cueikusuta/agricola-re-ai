// B138 森の守護者 (Forest Guardian) - per-card definition (Issue #3157).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authority: `data/bga-card-base-ledger.csv` row B138 `card_text`:
// 「このカードを出したとき、すぐに木材2を得る。ほかのプレイヤーは累積スペースから
// 木材5以上を取るたびに、その前にあなたに食料1を渡さなければならない。」
//
// Identity (ledger row B138 and `data/bga-card-specs/B138.json`):
// occupation, no play cost, 0 printed points, stays in the played area.
// Eligible for 3 and 4 players only (Consul Dirigens 127-147 numbering rule:
// ledger `eligible_2: no`, `eligible_3: yes`, `eligible_4: yes`; spec
// `bga.eligibility`), declared by the leading
// `Prerequisite { MinimumPlayers(3) }` guard (same pattern as A127 / B139).
//
// On play, immediately gain 2 wood via the existing `CardEffect::OnPlayGain`
// vocabulary. The mandatory pre-use 1-food tax on other players taking 5 or
// more wood from a wood accumulation space (`Forest`, `Copse`, `Grove`) is
// implemented as a card-specific live rule in this module (no new generic
// `CardEffect` / `PassiveRule` variant) and wired at the engine's space
// availability and accumulation-collection boundaries. Per
// `docs/rule-decisions.md` (2026-12-04, B138) and Unofficial Compendium v4.1,
// the tax is mandatory before taking the wood: a non-owner who cannot pay
// 1 food may not use that accumulation space (`TaxFailurePolicy::Illegal`),
// and the owner using their own card's wood spaces pays nothing.
//
// Registration: `build.rs` auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains, so
// B138 enters the default registry and 3-/4-player deal pools while staying
// excluded from 2-player pools and the 58-card `verified_basic_card_set(2)`.
//
// Spec: `data/bga-card-specs/B138.json`, test contract: `data/bga-card-tests/B138.json`.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use crate::model::{Good, Player, PublicState, Space};
use crate::player_targeting::{
    apply_space_use_tax, can_pay_space_use_tax, SpaceUseTax, TaxFailurePolicy,
};

const CARD_ID: &str = "B138";
const ON_PLAY_WOOD: u32 = 2;
const MIN_ACCUMULATED_WOOD: u32 = 5;
const TAX_FOOD: u32 = 1;

/// Returns the `CardDefinition` for B138 森の守護者 (Forest Guardian).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: ON_PLAY_WOOD,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn owns_b138(player: &Player) -> bool {
    player.played_cards.iter().any(|id| id == CARD_ID)
}

fn is_wood_accumulation_space(players: usize, space: Space) -> bool {
    matches!(space, Space::Forest | Space::Copse | Space::Grove)
        && space
            .accumulation_for(players)
            .is_some_and(|(good, _)| good == Good::Wood)
}

/// Total wood `actor` would take from `space` right now, or `None` if `space`
/// is not a wood accumulation space (`Forest`, `Copse`, `Grove`).
///
/// Counts both the native accumulated wood and any same-good extra wood
/// sitting on that space (`PublicState::space_extra_goods`).
pub(crate) fn wood_taken_from_accumulation(
    public: &PublicState,
    players: usize,
    space: Space,
) -> Option<u32> {
    if !is_wood_accumulation_space(players, space) {
        return None;
    }
    let native = public.accumulations.get(&space).copied().unwrap_or(0);
    let extra = public
        .space_extra_goods
        .get(&space)
        .and_then(|goods| goods.get(&Good::Wood))
        .copied()
        .unwrap_or(0);
    Some(native.saturating_add(extra))
}

fn other_b138_owners(public: &PublicState, actor: usize) -> Vec<usize> {
    let mut owners = Vec::new();
    for (seat, player) in public.players.iter().enumerate() {
        if seat != actor && owns_b138(player) {
            owners.push(seat);
        }
    }
    owners
}

fn tax_for_owner(owner: usize) -> SpaceUseTax {
    SpaceUseTax {
        owner,
        cost: vec![(Good::Food, TAX_FOOD)],
        if_cannot_pay: TaxFailurePolicy::Illegal,
    }
}

/// Total food `actor` must pay before taking from `space` under B138.
/// Returns `0` when the card set is disabled, `space` is not a wood
/// accumulation space (`Forest` / `Copse` / `Grove`), fewer than 5 wood would
/// be taken, or no other player owns B138.
pub(crate) fn required_food_tax_for_space(
    card_set: &CardSet,
    public: &PublicState,
    players: usize,
    actor: usize,
    space: Space,
) -> u32 {
    if !card_set.enabled() || actor >= public.players.len() {
        return 0;
    }
    let Some(wood_taken) = wood_taken_from_accumulation(public, players, space) else {
        return 0;
    };
    if wood_taken < MIN_ACCUMULATED_WOOD {
        return 0;
    }
    let count = other_b138_owners(public, actor).len();
    u32::try_from(count)
        .unwrap_or(u32::MAX)
        .saturating_mul(TAX_FOOD)
}

/// Whether `actor` is allowed under B138 to place on and collect `space`.
/// Non-owners who cannot pay the mandatory pre-use 1-food tax may not use
/// a wood accumulation space holding 5 or more wood (`TaxFailurePolicy::Illegal`).
pub(crate) fn can_use_space(
    card_set: &CardSet,
    public: &PublicState,
    players: usize,
    actor: usize,
    space: Space,
) -> bool {
    let required = required_food_tax_for_space(card_set, public, players, actor, space);
    if required == 0 {
        return true;
    }
    let mut total_needed = 0u32;
    for owner in other_b138_owners(public, actor) {
        let tax = tax_for_owner(owner);
        if !can_pay_space_use_tax(public, actor, &tax) {
            return false;
        }
        total_needed = total_needed.saturating_add(TAX_FOOD);
    }
    public.players[actor].supply.get(Good::Food) >= total_needed
}

/// Collect the mandatory B138 pre-use food tax from `actor` to every other
/// player who owns B138 when `actor` is about to take 5 or more wood from a
/// wood accumulation space.
///
/// Runs atomically BEFORE the accumulated wood is removed or granted to
/// `actor`. Returns `Ok(true)` if tax was collected, `Ok(false)` if no tax
/// applied, and `Err(...)` (with zero state mutation) if `actor` cannot pay.
pub(crate) fn collect_tax_before_taking(
    card_set: &CardSet,
    public: &mut PublicState,
    players: usize,
    actor: usize,
    space: Space,
) -> Result<bool, String> {
    if !card_set.enabled() || actor >= public.players.len() {
        return Ok(false);
    }
    let Some(wood_taken) = wood_taken_from_accumulation(public, players, space) else {
        return Ok(false);
    };
    if wood_taken < MIN_ACCUMULATED_WOOD {
        return Ok(false);
    }
    let owners = other_b138_owners(public, actor);
    if owners.is_empty() {
        return Ok(false);
    }
    // Pre-check total affordability and recipient overflow BEFORE any mutation.
    let required = u32::try_from(owners.len())
        .unwrap_or(u32::MAX)
        .saturating_mul(TAX_FOOD);
    let actor_food = public.players[actor].supply.get(Good::Food);
    if actor_food < required {
        return Err(format!(
            "B138 Forest Guardian requires {required} food before taking {wood_taken} wood \
             from {space:?}"
        ));
    }
    for &owner in &owners {
        if public.players[owner]
            .supply
            .get(Good::Food)
            .checked_add(TAX_FOOD)
            .is_none()
        {
            return Err("B138 Forest Guardian tax would overflow owner's food supply".into());
        }
    }
    let mut paid = false;
    for owner in owners {
        let tax = tax_for_owner(owner);
        if apply_space_use_tax(public, actor, &tax)? {
            paid = true;
        }
    }
    Ok(paid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::card_events::dispatch_play;
    use crate::cards::{
        all_per_card_definitions, apply_on_play_effects_at_round, can_play, card_set_for_game,
        play, verified_band_a_cards, verified_basic_card_set, CardState,
    };
    use crate::engine::{Action, Detail};
    use crate::hard_cluster_4_ops::{b138_collect_tax, b138_on_play_wood, b138_tax_applies};
    use crate::model::{Config, Game};
    use crate::pending::{PendingDecision, PendingKind, PendingResolution};
    use crate::registry::build_default_registry;
    use crate::undeployed_person_ops::{deploy_undeployed_person, DeployUndeployedPersonResult};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B138.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B138.json"
    ));

    fn make_hands(set: &CardSet, players: usize, preferred: &[(usize, &str)]) -> Vec<Vec<String>> {
        let mut hands = vec![Vec::new(); players];
        let mut used = std::collections::BTreeSet::new();
        for &(seat, card_id) in preferred {
            assert!(
                set.definition(card_id).is_some(),
                "expected {card_id} in card set"
            );
            hands[seat].push(card_id.to_owned());
            used.insert(card_id.to_owned());
        }
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let pool: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !used.contains(&card.id))
                .map(|card| card.id.clone())
                .collect();
            let mut pool_iter = pool.into_iter();
            for (seat, hand) in hands.iter_mut().enumerate() {
                let current = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|c| c.kind == kind))
                    .count();
                let needed = 7usize.saturating_sub(current);
                let added: Vec<String> = pool_iter.by_ref().take(needed).collect();
                assert_eq!(
                    added.len(),
                    needed,
                    "not enough {kind:?} cards for seat {seat}"
                );
                for id in &added {
                    used.insert(id.clone());
                }
                hand.extend(added);
            }
        }
        hands
    }

    fn game_with_b138_in_hand(players: usize, seed: u64) -> Game {
        let set = card_set_for_game(players, true);
        assert!(set.definition(CARD_ID).is_some());
        let hands = make_hands(&set, players, &[(0, CARD_ID)]);
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("3+/4p game with B138 in hand")
    }

    fn game_with_b138_already_played(players: usize, owner: usize, seed: u64) -> Game {
        let set = card_set_for_game(players, true);
        assert!(set.definition(CARD_ID).is_some());
        let hands = make_hands(&set, players, &[(owner, CARD_ID)]);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("3+/4p game with B138 assigned to owner");
        game.public.players[owner]
            .played_cards
            .retain(|id| id != CARD_ID);
        game.cards.hands[owner].retain(|id| id != CARD_ID);
        game.cards.undealt.retain(|id| id != CARD_ID);
        game.public.players[owner]
            .played_cards
            .push(CARD_ID.to_owned());
        game
    }

    #[test]
    fn b138_definition_matches_ledger_spec_and_eligibility() {
        let def = card_definition();
        assert_eq!(def.id, "B138");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.use_limit.is_none());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 2,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B138 spec JSON");
        assert_eq!(spec["card_id"], "B138");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "森の守護者");
        assert_eq!(spec["identity"]["name_en"], "Forest Guardian");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B138 test contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            [
                "B138-on-play",
                "B138-tax",
                "B138-below-threshold",
                "B138-timing-pending",
            ]
        );

        // Keep the standalone helpers in hard_cluster_4_ops in lockstep.
        assert_eq!(b138_on_play_wood(), ON_PLAY_WOOD);
        assert!(b138_tax_applies(Space::Forest, 5));
        assert!(b138_tax_applies(Space::Copse, 6));
        assert!(b138_tax_applies(Space::Grove, 9));
        assert!(!b138_tax_applies(Space::Forest, 4));
        assert!(!b138_tax_applies(Space::DayLaborer, 5));
        let mut actor = Player::new(0, 0);
        let mut owner = Player::new(1, 0);
        actor.supply.set(Good::Food, 1);
        b138_collect_tax(&mut actor, &mut owner).expect("helper tax payment succeeds");
        assert_eq!(actor.supply.get(Good::Food), 0);
        assert_eq!(owner.supply.get(Good::Food), 1);
    }

    #[test]
    fn b138_is_auto_collected_and_reachable_only_at_three_plus_players() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD_ID)
            .collect();
        assert_eq!(collected, vec![card_definition()]);

        assert!(verified_band_a_cards()
            .iter()
            .any(|card| card.id == CARD_ID));
        assert!(verified_basic_card_set(2)
            .expect("verified 2p set")
            .definition(CARD_ID)
            .is_none());

        let registry = build_default_registry().expect("default registry builds");
        let reg_card = registry
            .get_by_external(CARD_ID)
            .expect("B138 in default registry");
        assert_eq!(
            reg_card.review.eligible_at_2,
            crate::card_pool::Eligibility::No
        );
        assert_eq!(
            reg_card.review.eligible_at_3,
            crate::card_pool::Eligibility::Yes
        );
        assert_eq!(
            reg_card.review.eligible_at_4,
            crate::card_pool::Eligibility::Yes
        );

        let set2 = card_set_for_game(2, true);
        let set3 = card_set_for_game(3, true);
        let set4 = card_set_for_game(4, true);
        assert!(set2.definition(CARD_ID).is_none());
        assert!(set3.definition(CARD_ID).is_some());
        assert!(set4.definition(CARD_ID).is_some());
        assert!(set2.validate(2).is_ok());
        assert!(set3.validate(3).is_ok());
        assert!(set4.validate(4).is_ok());

        let single = CardSet {
            definitions: vec![card_definition()],
        };
        let err2 = single
            .projected_for_players(2)
            .expect_err("B138 must not project to 2p");
        assert!(err2.contains(CARD_ID));
        assert!(single.validate(2).is_err());
        assert!(single.projected_for_players(3).is_ok());
        assert!(single.projected_for_players(4).is_ok());
        let player = Player::new(0, 0);
        assert!(can_play(
            &set3,
            set3.definition(CARD_ID).unwrap(),
            &player,
            1,
            0
        ));
        assert!(can_play(
            &set4,
            set4.definition(CARD_ID).unwrap(),
            &player,
            1,
            0
        ));
    }

    #[test]
    fn b138_on_play_grants_two_wood_in_helper_dispatch_and_live_game() {
        // 1. Legacy helper `cards::play` and `apply_on_play_effects_at_round`.
        let single = CardSet {
            definitions: vec![card_definition()],
        };
        let mut hand = vec![CARD_ID.to_owned()];
        let mut p = Player::new(0, 0);
        play(
            &single,
            &mut hand,
            &mut p,
            CARD_ID,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("legacy play B138");
        assert!(hand.is_empty());
        assert_eq!(p.supply.get(Good::Wood), 2);
        assert_eq!(p.supply.get(Good::Food), 0);
        assert!(p.played_cards.iter().any(|id| id == CARD_ID));

        let mut projected = Player::new(0, 0);
        apply_on_play_effects_at_round(&single, &mut projected, CARD_ID, Some(1))
            .expect("apply_on_play_effects_at_round B138");
        assert_eq!(projected.supply.get(Good::Wood), 2);

        // 2. Event dispatcher `dispatch_play`.
        let set3 = card_set_for_game(3, true);
        let mut cards = CardState {
            hands: vec![vec![CARD_ID.to_owned()], vec![], vec![]],
            ..CardState::default()
        };
        let mut players = vec![Player::new(0, 0), Player::new(1, 0), Player::new(2, 0)];
        players[0].played_cards.push(CARD_ID.to_owned());
        let mut market = Vec::new();
        let mut well = std::collections::BTreeMap::new();
        let used = std::collections::BTreeSet::new();
        let mut budget = 64u32;
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            &set3,
            0,
            CARD_ID,
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            1,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .expect("dispatch_play B138");
        assert!(pending.is_none());
        assert_eq!(players[0].supply.get(Good::Wood), 2);

        // 3. Live 3-player game playing B138 on Lessons in round 1.
        let mut game = game_with_b138_in_hand(3, 3157);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD_ID.to_owned(),
            },
        })
        .expect("play B138 on Lessons in 3p game");
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_before + 2
        );
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD_ID));
        game.validate().expect("valid game after playing B138");
    }

    #[test]
    fn b138_non_owner_pays_one_food_before_taking_five_or_more_wood() {
        // Forest with 5 wood in a 3-player game.
        let mut game = game_with_b138_already_played(3, 0, 3158);
        game.public.active_player = 1;
        game.public.players[0].supply.set(Good::Food, 0);
        game.public.players[1].supply.set(Good::Food, 2);
        let wood_before = game.public.players[1].supply.get(Good::Wood);
        game.public.accumulations.insert(Space::Forest, 5);

        assert!(game.available_spaces().contains(&Space::Forest));
        assert!(game.legal_spaces().contains(&Space::Forest));

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("non-owner with 2 food pays 1 food and takes 5 wood");

        assert_eq!(game.public.players[1].supply.get(Good::Food), 1);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 1);
        assert_eq!(
            game.public.players[1].supply.get(Good::Wood),
            wood_before + 5
        );
        assert!(!game.public.accumulations.contains_key(&Space::Forest));
        game.validate().expect("valid game after B138 Forest tax");

        // Grove with 6 wood in a 3-player game.
        let mut grove_game = game_with_b138_already_played(3, 2, 3159);
        grove_game.public.active_player = 1;
        grove_game.public.players[2].supply.set(Good::Food, 1);
        grove_game.public.players[1].supply.set(Good::Food, 1);
        let grove_wood_before = grove_game.public.players[1].supply.get(Good::Wood);
        grove_game.public.accumulations.insert(Space::Grove, 6);

        assert!(grove_game.available_spaces().contains(&Space::Grove));
        grove_game
            .apply(Action {
                space: Space::Grove,
                detail: Detail::None,
            })
            .expect("non-owner pays 1 food on Grove with 6 wood");
        assert_eq!(grove_game.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(grove_game.public.players[2].supply.get(Good::Food), 2);
        assert_eq!(
            grove_game.public.players[1].supply.get(Good::Wood),
            grove_wood_before + 6
        );
        grove_game
            .validate()
            .expect("valid game after B138 Grove tax");

        // Copse with 5 wood in a 4-player game.
        let mut copse_game = game_with_b138_already_played(4, 3, 3160);
        copse_game.public.active_player = 1;
        copse_game.public.players[3].supply.set(Good::Food, 0);
        copse_game.public.players[1].supply.set(Good::Food, 3);
        let copse_wood_before = copse_game.public.players[1].supply.get(Good::Wood);
        copse_game.public.accumulations.insert(Space::Copse, 5);

        assert!(copse_game.available_spaces().contains(&Space::Copse));
        copse_game
            .apply(Action {
                space: Space::Copse,
                detail: Detail::None,
            })
            .expect("non-owner pays 1 food on Copse with 5 wood in 4p");
        assert_eq!(copse_game.public.players[1].supply.get(Good::Food), 2);
        assert_eq!(copse_game.public.players[3].supply.get(Good::Food), 1);
        assert_eq!(
            copse_game.public.players[1].supply.get(Good::Wood),
            copse_wood_before + 5
        );
        copse_game
            .validate()
            .expect("valid game after B138 Copse tax");

        // Extra wood placed on Forest (`space_extra_goods`) pushes total taken to 5.
        let mut extra_game = game_with_b138_already_played(3, 0, 3161);
        extra_game.public.active_player = 1;
        extra_game.public.players[0].supply.set(Good::Food, 0);
        extra_game.public.players[1].supply.set(Good::Food, 1);
        let extra_wood_before = extra_game.public.players[1].supply.get(Good::Wood);
        extra_game.public.accumulations.insert(Space::Forest, 3);
        extra_game
            .public
            .space_extra_goods
            .entry(Space::Forest)
            .or_default()
            .insert(Good::Wood, 2);

        // Owner seat 0 has 0 food but is exempt.
        assert!(can_use_space(
            &extra_game.card_set,
            &extra_game.public,
            3,
            0,
            Space::Forest
        ));
        // Non-owner seat 1 has 1 food so CAN use it; dropping to 0 food blocks seat 1
        // while owner seat 0 remains allowed.
        assert!(can_use_space(
            &extra_game.card_set,
            &extra_game.public,
            3,
            1,
            Space::Forest
        ));
        let mut broke_extra = extra_game.public.clone();
        broke_extra.players[1].supply.set(Good::Food, 0);
        assert!(!can_use_space(
            &extra_game.card_set,
            &broke_extra,
            3,
            1,
            Space::Forest
        ));
        assert!(can_use_space(
            &extra_game.card_set,
            &broke_extra,
            3,
            0,
            Space::Forest
        ));
        assert!(extra_game.available_spaces().contains(&Space::Forest));
        extra_game
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .expect("native 3 + extra 2 = 5 wood triggers B138 tax");
        assert_eq!(extra_game.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(extra_game.public.players[0].supply.get(Good::Food), 1);
        assert_eq!(
            extra_game.public.players[1].supply.get(Good::Wood),
            extra_wood_before + 5
        );
        extra_game
            .validate()
            .expect("valid game after extra-wood B138 tax");
    }

    #[test]
    fn b138_below_five_wood_incurs_no_tax_and_allows_zero_food() {
        let mut game = game_with_b138_already_played(3, 0, 3162);
        game.public.active_player = 1;
        game.public.players[0].supply.set(Good::Food, 2);
        game.public.players[1].supply.set(Good::Food, 0);
        let wood_before = game.public.players[1].supply.get(Good::Wood);
        game.public.accumulations.insert(Space::Forest, 4);

        assert!(game.available_spaces().contains(&Space::Forest));
        assert!(game.legal_spaces().contains(&Space::Forest));
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("4 wood is below threshold 5: 0-food opponent succeeds with no tax");

        assert_eq!(game.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(game.public.players[0].supply.get(Good::Food), 2);
        assert_eq!(
            game.public.players[1].supply.get(Good::Wood),
            wood_before + 4
        );
        game.validate()
            .expect("valid game after below-threshold Forest");

        // Non-wood accumulation space with 5 goods is never taxed.
        let mut clay_game = game_with_b138_already_played(3, 0, 3163);
        clay_game.public.active_player = 1;
        clay_game.public.players[0].supply.set(Good::Food, 3);
        clay_game.public.players[1].supply.set(Good::Food, 0);
        clay_game.public.accumulations.insert(Space::ClayPit, 5);
        assert!(clay_game.available_spaces().contains(&Space::ClayPit));
        clay_game
            .apply(Action {
                space: Space::ClayPit,
                detail: Detail::None,
            })
            .expect("ClayPit with 5 clay is not a wood accumulation space");
        assert_eq!(clay_game.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(clay_game.public.players[0].supply.get(Good::Food), 3);
        clay_game.validate().expect("valid game after ClayPit use");
    }

    #[test]
    fn b138_zero_food_non_owner_cannot_use_five_plus_wood_accumulation() {
        for (players, space) in [
            (3usize, Space::Forest),
            (3, Space::Grove),
            (4, Space::Copse),
        ] {
            let mut game = game_with_b138_already_played(players, 0, 3164);
            game.public.active_player = 1;
            game.public.players[0].supply.set(Good::Food, 1);
            game.public.players[1].supply.set(Good::Food, 0);
            game.public.accumulations.insert(space, 5);
            let before = game.public.clone();

            assert!(
                !game.available_spaces().contains(&space),
                "{space:?} must not be in available_spaces for 0-food non-owner"
            );
            assert!(
                !game.legal_spaces().contains(&space),
                "{space:?} must not be in legal_spaces for 0-food non-owner"
            );
            let action = Action {
                space,
                detail: Detail::None,
            };
            assert!(game.validate_action(&action).is_err());
            assert!(game.apply(action.clone()).is_err());
            assert_eq!(game.public, before);

            assert!(game.apply_with_decisions(action.clone()).is_err());
            assert_eq!(game.public, before);

            // Direct execute_work must also reject atomically without mutating state.
            assert!(game.execute_work(1, &action).is_err());
            assert_eq!(game.public, before);
        }
    }

    #[test]
    fn b138_owner_taking_own_five_plus_wood_pays_no_tax_and_needs_no_food() {
        let mut game = game_with_b138_already_played(3, 0, 3165);
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Food, 0);
        let wood_before = game.public.players[0].supply.get(Good::Wood);
        game.public.accumulations.insert(Space::Forest, 6);

        assert!(game.available_spaces().contains(&Space::Forest));
        assert!(game.legal_spaces().contains(&Space::Forest));
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("B138 owner takes 6 wood from Forest without paying tax");

        assert_eq!(game.public.players[0].supply.get(Good::Food), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Wood),
            wood_before + 6
        );
        game.validate().expect("valid game after owner uses Forest");
    }

    #[test]
    fn b138_save_load_and_replay_preserve_tax_state_and_hash() {
        // Full live 3-round game. A 3p round closes only after six placements
        // (2 workers per seat), so every round below drives all six, and the
        // Starting Player space is never taken so seat 0 starts each round.
        // R1 seat 0 plays B138 on Lessons (2 wood); R1 seat 1 takes Forest's
        // starting 3 wood below the tax threshold; R3 Forest is back to 6 wood
        // (3 from R2 + 3 at the R3 start), so seat 1 pays 1 food to seat 0
        // before taking it.
        let set = card_set_for_game(3, true);
        let hands = make_hands(&set, 3, &[(0, CARD_ID)]);
        let config = Config {
            players: 3,
            seed: 3166,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .expect("setup replay game");
        game.record_events = true;

        // Round 1 (Forest starts at 3 wood from round-1 start, below 5).
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD_ID.to_owned(),
            },
        })
        .expect("R1 seat 0 plays B138");
        assert_eq!(game.public.players[0].supply.get(Good::Wood), 2);
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("R1 seat 1 ReedBank");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("R1 seat 2 DayLaborer");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("R1 seat 0 ClayPit");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("R1 seat 1 takes 3 wood with no tax due");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("R1 seat 2 Fishing");

        // Round 2 (non-harvest): six more placements; Forest and Grove
        // accumulate back up, and seat 2 plows its first field (cells 0 and 5
        // are the starting rooms, so cell 1 is empty and needs no neighbor).
        assert_eq!(game.public.round, 2);
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("R2 seat 0 ClayPit");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("R2 seat 1 Fishing");
        game.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 1 },
        })
        .expect("R2 seat 2 Farmland plows cell 1");
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("R2 seat 0 ReedBank");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("R2 seat 1 DayLaborer");
        game.apply(Action {
            space: Space::Grove,
            detail: Detail::None,
        })
        .expect("R2 seat 2 Grove stays below the tax threshold");

        // Round 3: Forest has 6 wood (3 in R2 + 3 in R3 >= 5).
        assert_eq!(game.public.round, 3);
        let forest_wood = game
            .public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0);
        assert!(
            forest_wood >= 5,
            "expected Forest >= 5 wood, got {forest_wood}"
        );
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("R3 seat 0 GrainSeeds");
        let owner_food_before = game.public.players[0].supply.get(Good::Food);
        let taker_food_before = game.public.players[1].supply.get(Good::Food);
        let taker_wood_before = game.public.players[1].supply.get(Good::Wood);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("R3 seat 1 takes taxed Forest");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("R3 seat 2 DayLaborer");

        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            owner_food_before + 1
        );
        assert_eq!(
            game.public.players[1].supply.get(Good::Food),
            taker_food_before - 1
        );
        assert_eq!(
            game.public.players[1].supply.get(Good::Wood),
            taker_wood_before + forest_wood
        );

        // Round 3's second placements close the round.
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("R3 seat 0 ReedBank");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("R3 seat 1 Fishing");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("R3 seat 2 ClayPit");
        game.validate()
            .expect("valid game after full 3-round B138 tax sequence");

        // Save / load preserves state and state_hash.
        let saved_json = game.save_json().expect("save B138 taxed game");
        let loaded = Game::load_json(&saved_json).expect("load B138 taxed game");
        assert_eq!(loaded.public, game.public);
        assert_eq!(loaded.state_hash(), game.state_hash());

        // Full replay from initial setup reproduces the exact taxed state and hash.
        let replayed = Game::replay_with_setup_and_start_player(
            config,
            set,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .expect("replay B138 play and taxed Forest action");
        assert_eq!(replayed.public, game.public);
        assert_eq!(replayed.state_hash(), game.state_hash());
    }

    #[test]
    fn b138_multiple_owners_and_atomic_zero_food_rejection() {
        // B138 is dealt once, so a legal game ever has a single owner: the
        // live path below pins the single-owner zero-food rejection. The
        // two-owner payment is impossible in a legal game, so it is asserted
        // through the shared collect_tax_before_taking routine the engine
        // wires in, against a hand-built two-owner public state.
        let mut game = game_with_b138_already_played(4, 0, 3167);
        game.public.active_player = 1;
        game.public.accumulations.insert(Space::Forest, 5);

        // 0 food cannot pay the single owner (seat 0): rejected atomically.
        game.public.players[1].supply.set(Good::Food, 0);
        game.public.players[0].supply.set(Good::Food, 0);
        game.public.players[2].supply.set(Good::Food, 0);
        let snapshot = game.public.clone();
        assert!(!can_use_space(
            &game.card_set,
            &game.public,
            4,
            1,
            Space::Forest
        ));
        assert!(!game.available_spaces().contains(&Space::Forest));
        assert!(game
            .apply(Action {
                space: Space::Forest,
                detail: Detail::None,
            })
            .is_err());
        assert_eq!(game.public, snapshot);
        assert!(
            collect_tax_before_taking(&game.card_set, &mut game.public, 4, 1, Space::Forest)
                .is_err()
        );
        assert_eq!(game.public, snapshot);

        // Two owners: seat 2 holding a second B138 cannot arise in a legal
        // game, so build the state directly and drive the shared routine.
        let mut two_owners = game.public.clone();
        two_owners.players[2].played_cards.push(CARD_ID.to_owned());

        // 1 food cannot pay both owners (seat 0 and seat 2): rejected
        // atomically, with zero state mutation.
        two_owners.players[1].supply.set(Good::Food, 1);
        let before = two_owners.clone();
        assert!(!can_use_space(
            &game.card_set,
            &two_owners,
            4,
            1,
            Space::Forest
        ));
        assert!(
            collect_tax_before_taking(&game.card_set, &mut two_owners, 4, 1, Space::Forest)
                .is_err()
        );
        assert_eq!(two_owners, before);

        // 2 food pays 1 food to each owner atomically, before any wood moves.
        two_owners.players[1].supply.set(Good::Food, 2);
        assert!(can_use_space(
            &game.card_set,
            &two_owners,
            4,
            1,
            Space::Forest
        ));
        assert!(
            collect_tax_before_taking(&game.card_set, &mut two_owners, 4, 1, Space::Forest)
                .expect("2 food pays both B138 owners")
        );
        assert_eq!(two_owners.players[1].supply.get(Good::Food), 0);
        assert_eq!(two_owners.players[0].supply.get(Good::Food), 1);
        assert_eq!(two_owners.players[2].supply.get(Good::Food), 1);
        assert_eq!(
            two_owners.accumulations.get(&Space::Forest).copied(),
            Some(5),
            "tax must run before the accumulated wood is taken"
        );
    }

    #[test]
    fn b138_undeployed_person_and_nightworker_respect_tax() {
        // 1. C003 undeployed person deployment onto Forest with 5 wood.
        let mut c003_set = card_set_for_game(3, true);
        if c003_set.definition("C003").is_none() {
            c003_set
                .definitions
                .push(crate::cards::card_definition("C003").expect("C003 defined"));
        }
        let hands = make_hands(&c003_set, 3, &[(0, CARD_ID), (1, "C003")]);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3168,
                additional_action_space_enabled: false,
            },
            c003_set,
            hands,
            1,
        )
        .expect("setup C003 + B138 game");
        game.cards.hands[0].retain(|id| id != CARD_ID);
        game.cards.hands[1].retain(|id| id != "C003");
        game.cards
            .undealt
            .retain(|id| id != CARD_ID && id != "C003");
        game.public.players[0].played_cards.push(CARD_ID.to_owned());
        game.public.players[1].played_cards.push("C003".to_owned());
        game.public.active_player = 1;
        game.public.players[1].family = 3;
        game.public.work_quota[1] = 3;
        game.public.workers_placed[1] = 1;
        game.public.accumulations.insert(Space::Forest, 5);

        // 0 food -> SpaceNotAvailable.
        game.public.players[1].supply.set(Good::Food, 0);
        let blocked = deploy_undeployed_person(&mut game, 1, Space::Forest, Detail::None)
            .expect("deploy_undeployed_person returns Ok(SpaceNotAvailable)");
        assert_eq!(blocked, DeployUndeployedPersonResult::SpaceNotAvailable);

        // 1 food -> deploys, pays 1 food to seat 0, gains 5 wood. Seat 0's
        // starting food is not 0, so the payment is asserted as a delta.
        game.public.players[1].supply.set(Good::Food, 1);
        let wood_before = game.public.players[1].supply.get(Good::Wood);
        let owner_food_before = game.public.players[0].supply.get(Good::Food);
        let deployed = deploy_undeployed_person(&mut game, 1, Space::Forest, Detail::None)
            .expect("deploy_undeployed_person succeeds");
        assert_eq!(
            deployed,
            DeployUndeployedPersonResult::Deployed {
                space: Space::Forest
            }
        );
        assert_eq!(game.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            owner_food_before + 1
        );
        assert_eq!(
            game.public.players[1].supply.get(Good::Wood),
            wood_before + 5
        );

        // 2. C125 Nightworker pending placement resolution and direct helper respect B138.
        let mut c125_set = card_set_for_game(3, true);
        if c125_set.definition("C125").is_none() {
            c125_set
                .definitions
                .push(crate::cards::card_definition("C125").expect("C125 defined"));
        }
        let c125_hands = make_hands(&c125_set, 3, &[(0, CARD_ID), (1, "C125")]);
        let mut night = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3169,
                additional_action_space_enabled: false,
            },
            c125_set,
            c125_hands,
            1,
        )
        .expect("setup C125 + B138 game");
        night.cards.hands[0].retain(|id| id != CARD_ID);
        night.cards.hands[1].retain(|id| id != "C125");
        night
            .cards
            .undealt
            .retain(|id| id != CARD_ID && id != "C125");
        night.public.players[0]
            .played_cards
            .push(CARD_ID.to_owned());
        night.public.players[1].played_cards.push("C125".to_owned());
        night.public.players[1].supply.set(Good::Wood, 0);
        night.public.players[1].supply.set(Good::Food, 0);
        night.public.accumulations.insert(Space::Forest, 5);

        // 0 food -> direct night placement rejected atomically.
        night
            .apply_before_work_phase_worker_placement(1, Space::Forest)
            .expect_err("0-food night placement cannot take 5 wood under B138");

        // Live pending decision resolution with 0 food -> rejected atomically.
        let hash = night.state_hash();
        night.pending = Some(PendingDecision::new(
            0,
            1,
            PendingKind::BeforeWorkPhaseWorkerPlacement {
                source_card: "C125".to_string(),
                options: vec![Space::Forest],
            },
            hash,
            serde_json::json!({ "type": "before_work_phase_placement", "owner": 1 }),
        ));
        let before_pending = night.public.clone();
        night
            .resolve_pending_and_resume(PendingResolution::BeforeWorkPhaseWorkerPlacement {
                space: Some(Space::Forest),
            })
            .expect_err("0-food C125 resolution cannot take 5 wood under B138");
        assert_eq!(night.public, before_pending);

        // With 1 food -> resolves, pays 1 food to seat 0, and gains 5 wood.
        // The pending decision pins the state hash, so re-create it after the
        // food mutation that makes the payment possible; seat 0's starting
        // food is not 0, so its payment is asserted as a delta.
        night.public.players[1].supply.set(Good::Food, 1);
        let owner_food_before_night = night.public.players[0].supply.get(Good::Food);
        let wood_before_night = night.public.players[1].supply.get(Good::Wood);
        let hash_after_food = night.state_hash();
        night.pending = Some(PendingDecision::new(
            0,
            1,
            PendingKind::BeforeWorkPhaseWorkerPlacement {
                source_card: "C125".to_string(),
                options: vec![Space::Forest],
            },
            hash_after_food,
            serde_json::json!({ "type": "before_work_phase_placement", "owner": 1 }),
        ));
        night
            .resolve_pending_and_resume(PendingResolution::BeforeWorkPhaseWorkerPlacement {
                space: Some(Space::Forest),
            })
            .expect("1-food C125 resolution pays B138 tax and takes 5 wood");
        assert_eq!(night.public.players[1].supply.get(Good::Food), 0);
        assert_eq!(
            night.public.players[0].supply.get(Good::Food),
            owner_food_before_night + 1
        );
        assert_eq!(
            night.public.players[1].supply.get(Good::Wood),
            wood_before_night + 5
        );
    }
}
