// B150 大規模農家 (Large-Scale Farmer) - per-card definition (Issue #3529).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authority: `data/bga-card-base-ledger.csv` row B150 `card_text`:
// 「アクションスペース「農場拡充」か「大きい進歩」を使うたびに、その後でもう一方
// が空いていれば、食料1を払って同じ人物を移動させてそこを使える。（各手番1回まで）」
//
// Identity (ledger row B150 and `data/bga-card-specs/B150.json`):
// occupation, no play cost, no printed prerequisite, 0 printed points,
// stays in the played area. Eligible for 4 players only (ledger
// `eligible_2: no`, `eligible_3: no`, `eligible_4: yes`; Consul Dirigens
// numbering rule; spec `bga.eligibility`), declared by the leading
// `MinimumPlayers(4)` prerequisite guard (same pattern as B157).
//
// Effect: each time the owner uses Farm Expansion or Major Improvement and
// the other space is empty afterwards, the owner may pay 1 food to move
// the same person onto that other space and use it there. Once per turn.
//
// Mechanism (the A129 Swagman shape): the combined turn is submitted as one
// `Action` whose detail wraps the first step's detail in
// `Detail::WithConstructionPayment` with the B150 payment
// (`ConstructionPayment::B150MoveToOther { second }`). The engine strips
// the wrapper for the first step (`Action::swagman_step` in
// `src/engine/swagman.rs`), commits the first placement, then
// `commit_b150_second_step` pays the 1 food, relocates the same worker
// with `MoveAndVacate { ignore_occupancy: false }`, and executes the
// second step as an ordinary action on the other space. Because the
// second step is a plain action (a nested B150 wrapper is refused), one
// combined action can move at most once, which is exactly the printed
// once-per-turn cap; a later turn of the same round may use it again.
// Applying the move without B150 in play, with the other space occupied,
// or without the 1 food fails atomically: the commit runs on the
// engine's transactional clone (A129 precedent).
//
// The definition itself is the `LargeScaleFarmer` passive marker read live
// by that commit path (like `PassiveRule::Swagman`), plus the
// `MinimumPlayers(4)` guard. Legal-action enumeration does not yet
// generate the combined wrapper (the same discoverability limit as
// A129's `SwagmanBuild`); callers submit the two-space turn directly.
//
// Sources: ledger card_text row B150 (source
// https://agricola.cloudfree.jp/?p=3107, checked 2026-11-09; not an
// official Lookout text), `data/bga-card-specs/B150.json`
// (`bga_checked`, no unresolved fields), and the Unofficial Compendium
// v4.1 ERRATA recorded there (once per turn, not once per round;
// permanent), checked 2026-12-04. Test contract:
// `data/bga-card-tests/B150.json` (B150-normal / B150-not-triggered).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};
use crate::engine::{Action, ConstructionPayment, Detail};
use crate::model::Space;

const CARD_ID: &str = "B150";

/// Food paid to move the same person onto the other space of the pair.
pub(crate) const MOVE_FOOD_COST: u32 = 1;

/// Returns the CardDefinition for B150 大規模農家 (Large-Scale Farmer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::Passive {
                rule: PassiveRule::LargeScaleFarmer,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// The other space of B150's pair: Farm Expansion <-> Major Improvement.
pub(crate) fn other_space(space: Space) -> Option<Space> {
    match space {
        Space::FarmExpansion => Some(Space::MajorImprovement),
        Space::MajorImprovement => Some(Space::FarmExpansion),
        _ => None,
    }
}

/// The follow-up action carried by a B150 combined action, if any. Only a
/// wrapper whose own space is one of the pair counts, so a stray payment
/// on an unrelated space stays an ordinary construction-payment error on
/// the first-step path instead of being read as a B150 move.
pub(crate) fn second_action(action: &Action) -> Option<Action> {
    let Detail::WithConstructionPayment {
        payment: ConstructionPayment::B150MoveToOther { second },
        ..
    } = &action.detail
    else {
        return None;
    };
    other_space(action.space)?;
    Some((**second).clone())
}

/// The first step of a B150 combined action (the wrapper lowered to the
/// ordinary first-space action), for the engine's execution paths.
pub(crate) fn first_step(action: &Action) -> Option<Action> {
    let Detail::WithConstructionPayment {
        detail,
        payment: ConstructionPayment::B150MoveToOther { .. },
    } = &action.detail
    else {
        return None;
    };
    other_space(action.space)?;
    Some(Action {
        space: action.space,
        detail: (**detail).clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards,
        verified_basic_card_set, CardDefinition, CardSet,
    };
    use crate::model::{Config, Game, Good, Improvement, Player, RoundCard};
    use crate::registry::build_default_registry;
    use crate::worker_relocation::PlacementStatus;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B150.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B150.json"
    ));

    fn make_hands(set: &CardSet, players: usize) -> Vec<Vec<String>> {
        let mut hands = vec![Vec::new(); players];
        hands[0].push(CARD_ID.to_owned());
        let mut used = std::collections::BTreeSet::from([CARD_ID.to_owned()]);
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let pool: Vec<String> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !used.contains(&card.id))
                .map(|card| card.id.clone())
                .collect();
            let mut pool = pool.into_iter();
            for hand in hands.iter_mut() {
                let current = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|c| c.kind == kind))
                    .count();
                let needed = 7usize.saturating_sub(current);
                let added: Vec<String> = pool.by_ref().take(needed).collect();
                assert_eq!(added.len(), needed, "not enough {kind:?} cards");
                for id in &added {
                    used.insert(id.clone());
                }
                hand.extend(added);
            }
        }
        hands
    }

    /// A 4-player game where seat 0 either has B150 already in the played
    /// area (the B138 `already_played` fixture pattern) or only in hand,
    /// and it is seat 0's turn with nobody placed yet.
    fn b150_game(with_b150_played: bool, seed: u64) -> Game {
        let set = card_set_for_game(4, true);
        assert!(set.definition(CARD_ID).is_some(), "B150 in the 4p pool");
        let hands = make_hands(&set, 4);
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("4p game with B150 assigned to seat 0");
        if with_b150_played {
            game.cards.hands[0].retain(|id| id != CARD_ID);
            game.cards.undealt.retain(|id| id != CARD_ID);
            game.public.players[0]
                .played_cards
                .retain(|id| id != CARD_ID);
            game.public.players[0].played_cards.push(CARD_ID.to_owned());
        }
        // Major Improvement is a revealed round card: swap it into this
        // round's revealed slot (keeping the deck a partition of all 14
        // round cards) so the space is legally usable from the start.
        if !game.public.revealed.contains(&RoundCard::MajorImprovement) {
            let displaced = game.public.revealed[0];
            game.public.revealed[0] = RoundCard::MajorImprovement;
            if let Some(pos) = game
                .hidden_round_deck
                .iter()
                .position(|card| *card == RoundCard::MajorImprovement)
            {
                game.hidden_round_deck[pos] = displaced;
            }
        }
        game.public.active_player = 0;
        game
    }

    fn build_one_stable() -> Detail {
        Detail::Build {
            rooms: vec![],
            stables: vec![2],
        }
    }

    fn buy_well() -> Action {
        Action {
            space: Space::MajorImprovement,
            detail: Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
        }
    }

    /// One combined B150 turn: `first_detail` on `first_space`, then the
    /// same person moves to `second.space` and executes it there.
    fn combined(first_space: Space, first_detail: Detail, second: Action) -> Action {
        Action {
            space: first_space,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(first_detail),
                payment: ConstructionPayment::B150MoveToOther {
                    second: Box::new(second),
                },
            },
        }
    }

    fn fund_seat0(game: &mut Game, food: u32, wood: u32, stone: u32) {
        let supply = &mut game.public.players[0].supply;
        supply.set(Good::Food, food);
        supply.set(Good::Wood, wood);
        supply.set(Good::Stone, stone);
    }

    #[test]
    fn b150_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "B150");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::Passive {
                    rule: PassiveRule::LargeScaleFarmer,
                },
            ]
        );
        assert_eq!(MOVE_FOOD_COST, 1);
        assert_eq!(other_space(Space::FarmExpansion), Some(Space::MajorImprovement));
        assert_eq!(other_space(Space::MajorImprovement), Some(Space::FarmExpansion));
        assert_eq!(other_space(Space::Forest), None);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B150 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "大規模農家");
        assert_eq!(spec["identity"]["name_en"], "Large-Scale Farmer");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "no", "3": "no", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["optional"], true);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        assert_eq!(effect["steps"][0]["operation"], "spend_resource");
        assert_eq!(effect["steps"][0]["params"]["good"], "food");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["steps"][1]["operation"], "other");
        assert_eq!(
            effect["steps"][1]["params"]["kind"],
            "use_other_space_with_same_person"
        );
        assert_eq!(effect["steps"][1]["params"]["even_occupied"], false);
        assert_eq!(effect["steps"][1]["params"]["max_per_turn"], 1);
        assert_eq!(
            effect["steps"][1]["params"]["spaces"],
            serde_json::json!(["farm_expansion", "major_improvement"])
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B150 test contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, ["B150-normal", "B150-not-triggered"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec ids")
            .iter()
            .map(|id| id.as_str().expect("spec id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn b150_is_auto_collected_and_four_player_only() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD_ID)
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD_ID));
        assert!(verified_basic_card_set(2)
            .expect("verified 2p set")
            .definition(CARD_ID)
            .is_none());

        let registry = build_default_registry().expect("default registry builds");
        let reg_card = registry
            .get_by_external(CARD_ID)
            .expect("B150 in default registry");
        assert_eq!(reg_card.review.eligible_at_2, crate::card_pool::Eligibility::No);
        assert_eq!(reg_card.review.eligible_at_3, crate::card_pool::Eligibility::No);
        assert_eq!(reg_card.review.eligible_at_4, crate::card_pool::Eligibility::Yes);

        let set2 = card_set_for_game(2, true);
        let set3 = card_set_for_game(3, true);
        let set4 = card_set_for_game(4, true);
        assert!(set2.definition(CARD_ID).is_none());
        assert!(set3.definition(CARD_ID).is_none());
        assert!(set4.definition(CARD_ID).is_some());
        assert!(set2.validate(2).is_ok());
        assert!(set4.validate(4).is_ok());

        let single = CardSet {
            definitions: vec![card_definition()],
        };
        let err3 = single
            .projected_for_players(3)
            .expect_err("B150 must not project to 3p");
        assert!(err3.contains(CARD_ID));
        assert!(single.validate(3).is_err());
        assert!(single.projected_for_players(4).is_ok());
        assert!(can_play(
            &set4,
            set4.definition(CARD_ID).unwrap(),
            &Player::new(0, 0),
            1,
            0
        ));
    }

    #[test]
    fn b150_farm_expansion_then_major_improvement_moves_same_worker() {
        // Contract B150-normal: Farm Expansion first, Major Improvement
        // empty afterwards, pay 1 food and use it with the same person.
        let mut game = b150_game(true, 1501);
        // Stable (2 wood) + Well (1 wood + 3 stone) + B150 move fee (1 food).
        fund_seat0(&mut game, 3, 3, 3);
        let action = combined(Space::FarmExpansion, build_one_stable(), buy_well());
        game.apply(action).expect("combined B150 turn applies");

        let public = &game.public;
        let player = &public.players[0];
        assert!(player.farm[2].stable, "first step built the stable");
        assert_eq!(player.supply.get(Good::Wood), 0, "stable cost paid");
        assert!(
            player.improvements.contains(&Improvement::Well),
            "second step bought the Well"
        );
        assert_eq!(player.supply.get(Good::Stone), 0, "Well cost paid");
        assert_eq!(player.supply.get(Good::Food), 2, "exactly 1 food paid to move");
        assert_eq!(public.workers_placed[0], 1, "one person, one placement");
        assert_eq!(public.active_player, 1);
        assert!(!public.used.contains(&Space::FarmExpansion));
        assert!(public.used.contains(&Space::MajorImprovement));
        assert_eq!(public.space_occupants[&Space::MajorImprovement], 1);
        assert!(!public.space_occupancy_ledger.is_occupied(Space::FarmExpansion));
        assert_eq!(
            public.space_occupancy_ledger.occupant_count(Space::MajorImprovement),
            1
        );
        let record = public
            .round_placement_history
            .records
            .iter()
            .rev()
            .find(|record| record.player == 0)
            .expect("seat 0 placement record");
        assert_eq!(record.space, Space::FarmExpansion);
        assert_eq!(record.status, PlacementStatus::Relocated { target: Space::MajorImprovement });
        game.validate().expect("combined move leaves a valid state");
    }

    #[test]
    fn b150_major_improvement_then_farm_expansion_moves_same_worker() {
        let mut game = b150_game(true, 1502);
        fund_seat0(&mut game, 3, 3, 3);
        let second = Action {
            space: Space::FarmExpansion,
            detail: build_one_stable(),
        };
        let action = combined(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
            second,
        );
        game.apply(action).expect("combined B150 turn applies");

        let public = &game.public;
        let player = &public.players[0];
        assert!(player.improvements.contains(&Improvement::Well));
        assert_eq!(player.supply.get(Good::Stone), 0);
        assert!(player.farm[2].stable, "second step built the stable");
        assert_eq!(player.supply.get(Good::Wood), 0);
        assert_eq!(player.supply.get(Good::Food), 2, "exactly 1 food paid to move");
        assert_eq!(public.workers_placed[0], 1);
        assert!(!public.used.contains(&Space::MajorImprovement));
        assert!(public.used.contains(&Space::FarmExpansion));
        assert_eq!(public.space_occupants[&Space::FarmExpansion], 1);
        assert!(!public.space_occupancy_ledger.is_occupied(Space::MajorImprovement));
        game.validate().expect("combined move leaves a valid state");
    }

    #[test]
    fn b150_plain_use_without_move_keeps_worker_and_food() {
        // Contract B150-not-triggered: without paying the 1 food, the
        // other space is not used and the worker stays where placed.
        let mut game = b150_game(true, 1503);
        fund_seat0(&mut game, 3, 2, 2);
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: build_one_stable(),
        })
        .expect("plain Farm Expansion applies");
        let public = &game.public;
        let player = &public.players[0];
        assert!(player.farm[2].stable);
        assert!(!player.improvements.contains(&Improvement::Well));
        assert_eq!(player.supply.get(Good::Food), 3, "no move fee on a plain use");
        assert_eq!(player.supply.get(Good::Stone), 2);
        assert!(public.used.contains(&Space::FarmExpansion));
        assert!(!public.used.contains(&Space::MajorImprovement));
        assert_eq!(public.space_occupants[&Space::FarmExpansion], 1);
        game.validate().expect("plain use leaves a valid state");
    }

    #[test]
    fn b150_occupied_other_space_is_rejected_atomically() {
        let mut game = b150_game(true, 1504);
        fund_seat0(&mut game, 3, 2, 2);
        // Seat 1 already stands on Major Improvement this round.
        game.commit_worker_placement(1, Space::MajorImprovement);
        game.public.active_player = 0;
        let before = game.public.clone();
        let action = combined(Space::FarmExpansion, build_one_stable(), buy_well());
        assert!(game.apply(action).is_err(), "occupied other space rejects");
        assert_eq!(game.public, before, "rejection leaves the state untouched");

        // The plain first-space action remains available afterwards.
        game.apply(Action {
            space: Space::FarmExpansion,
            detail: build_one_stable(),
        })
        .expect("plain Farm Expansion still applies");
        assert!(game.public.used.contains(&Space::FarmExpansion));
        assert_eq!(game.public.players[0].supply.get(Good::Food), 3);
        game.validate().expect("state stays valid");
    }

    #[test]
    fn b150_insufficient_food_is_rejected_atomically() {
        let mut game = b150_game(true, 1505);
        fund_seat0(&mut game, 0, 2, 2);
        let before = game.public.clone();
        let action = combined(Space::FarmExpansion, build_one_stable(), buy_well());
        assert!(game.apply(action).is_err(), "0 food cannot pay the move");
        assert_eq!(game.public, before);
    }

    #[test]
    fn b150_combined_action_requires_b150_in_play() {
        let mut game = b150_game(false, 1506);
        fund_seat0(&mut game, 3, 2, 2);
        let before = game.public.clone();
        let action = combined(Space::FarmExpansion, build_one_stable(), buy_well());
        assert!(game.apply(action).is_err(), "wrapper without B150 in play rejects");
        assert_eq!(game.public, before);
    }

    #[test]
    fn b150_second_step_cannot_chain_another_move() {
        // Once per turn: a follow-up step carrying its own B150 wrapper
        // (which would move back to Farm Expansion) is refused.
        let mut game = b150_game(true, 1507);
        fund_seat0(&mut game, 3, 2, 2);
        let chained_second = combined(
            Space::MajorImprovement,
            Detail::Buy {
                improvement: Improvement::Well,
                instant_bake: 0,
            },
            Action {
                space: Space::FarmExpansion,
                detail: build_one_stable(),
            },
        );
        let action = combined(Space::FarmExpansion, build_one_stable(), chained_second);
        let before = game.public.clone();
        assert!(game.apply(action).is_err(), "chained move rejects");
        assert_eq!(game.public, before);
    }

    #[test]
    fn b150_second_action_on_wrong_space_is_rejected_atomically() {
        let mut game = b150_game(true, 1508);
        fund_seat0(&mut game, 3, 2, 2);
        let wrong_second = Action {
            space: Space::Forest,
            detail: Detail::None,
        };
        let action = combined(Space::FarmExpansion, build_one_stable(), wrong_second);
        let before = game.public.clone();
        assert!(game.apply(action).is_err(), "second step must be the other space");
        assert_eq!(game.public, before);
    }

    #[test]
    fn b150_normal_action_without_wrapper_is_not_a_move() {
        // Parsing helpers: plain actions carry neither step.
        let plain = Action {
            space: Space::FarmExpansion,
            detail: build_one_stable(),
        };
        assert!(second_action(&plain).is_none());
        assert!(first_step(&plain).is_none());
        let combined_action = combined(Space::FarmExpansion, build_one_stable(), buy_well());
        assert_eq!(first_step(&combined_action), Some(plain_action()));
        assert_eq!(second_action(&combined_action), Some(buy_well()));
    }

    fn plain_action() -> Action {
        Action {
            space: Space::FarmExpansion,
            detail: build_one_stable(),
        }
    }

    #[test]
    fn b150_game_save_and_reload_round_trips_after_move() {
        let mut game = b150_game(true, 1509);
        fund_seat0(&mut game, 3, 3, 3);
        game.apply(combined(
            Space::FarmExpansion,
            build_one_stable(),
            buy_well(),
        ))
        .expect("combined B150 turn applies");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before);
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
