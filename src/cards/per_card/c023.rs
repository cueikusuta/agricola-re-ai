// C023 雇用契約 (Job Contract) - per-card definition (Issue #3599).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authority: `data/bga-card-base-ledger.csv` row C023 `card_text`:
// 「アクションスペース「日雇い労働者」とその隣の「授業」が両方とも未占有の場合、
// 人物1人で両方をこの順番で使用できる。その後、両方のスペースは占有済みとみなす。」
//
// Identity (ledger row C023 and `data/bga-card-specs/C023.json`):
// minor improvement, no play cost, prerequisite 「職業を出していない」
// (must not have played any occupation), 0 printed points, stays in the
// played area. Eligible for 2, 3 and 4 players (ledger `eligible_2/3/4:
// yes`; spec `bga.eligibility`).
//
// Effect: if the Day Laborer space and the adjacent Lessons space are both
// unoccupied, one person may use both spaces in that order. Afterwards both
// spaces count as occupied. The permission is optional (「使用できる」): a
// plain Day Laborer use that leaves Lessons free stays legal, which is how
// the combined action below is submitted (B150 precedent) - callers choose
// between the plain action and the combined wrapper.
//
// Mechanism (the B150 / A129 shape): the combined turn is submitted as one
// `Action` on Day Laborer whose detail wraps the Day Laborer detail in
// `Detail::WithConstructionPayment` with the C023 payment
// (`ConstructionPayment::JobContractUseLessons { second }`). The engine
// strips the wrapper for the first step (`Action::swagman_step` in
// `src/engine/swagman.rs`), resolves Day Laborer, then
// `commit_c023_second_step` requires Lessons to still be unoccupied,
// records the same worker on both spaces with
// `DualSpaceKeepOccupied { ignore_occupancy: false }` (the origin is NOT
// vacated, unlike B150's move), and executes the Lessons step as an
// ordinary action (`Detail::PlayOccupation`). A `second` carrying its own
// C023 wrapper is refused: one combined action is one person's turn, so
// the Lessons step can never chain into another dual use. Applying the
// dual use without C023 in play, or with Lessons already occupied, fails
// atomically: the commit runs on the engine's transactional clone (B150
// precedent).
//
// The definition itself is the `JobContract` passive marker read live by
// that commit path (like `PassiveRule::LargeScaleFarmer`), plus the
// `MaximumOccupations(0)` prerequisite. Legal-action enumeration does not
// yet generate the combined wrapper (the same discoverability limit as
// B150's `B150MoveToOther`); callers submit the two-space turn directly.
//
// Sources: ledger card_text row C023 (source
// https://agricola.cloudfree.jp/?p=3066, checked 2026-11-09; not an
// official Lookout text), `data/bga-card-specs/C023.json`
// (`bga_checked`, no unresolved fields), and the non-official BoardGameGeek
// discussion of this card's printed 「両方のスペースは占有済みとみなす」
// (thread 3246947, 2024-02-14) corroborating that both spaces remain
// occupied after the dual use. No official ruling on the card was found;
// the interactions with the still-unimplemented C022 (Basket Chair) and
// B152 (Junior Artist) movement cards raised there are tracked by those
// cards' own issues. Test contract: `data/bga-card-tests/C023.json`
// (C023-normal / C023-lessons-taken / C023-prerequisite).

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
};
use crate::engine::{Action, ConstructionPayment, Detail};
use crate::model::Space;

const CARD_ID: &str = "C023";

/// First space of the printed pair, used first.
pub(crate) const FIRST_SPACE: Space = Space::DayLaborer;

/// Second space of the printed pair (the Lessons space adjacent to Day
/// Laborer), used second with the same person.
pub(crate) const SECOND_SPACE: Space = Space::Lessons;

/// Returns the CardDefinition for C023 雇用契約 (Job Contract).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: CARD_ID.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(0),
            },
            CardEffect::Passive {
                rule: PassiveRule::JobContract,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// The follow-up action carried by a C023 combined action, if any. Only a
/// wrapper whose own space is Day Laborer counts, so a stray payment on an
/// unrelated space stays an ordinary construction-payment error on the
/// first-step path instead of being read as a C023 dual use.
pub(crate) fn second_action(action: &Action) -> Option<Action> {
    let Detail::WithConstructionPayment {
        payment: ConstructionPayment::JobContractUseLessons { second },
        ..
    } = &action.detail
    else {
        return None;
    };
    if action.space != FIRST_SPACE {
        return None;
    }
    Some((**second).clone())
}

/// The first step of a C023 combined action (the wrapper lowered to the
/// ordinary Day Laborer action), for the engine's execution paths.
pub(crate) fn first_step(action: &Action) -> Option<Action> {
    let Detail::WithConstructionPayment {
        detail,
        payment: ConstructionPayment::JobContractUseLessons { .. },
    } = &action.detail
    else {
        return None;
    };
    if action.space != FIRST_SPACE {
        return None;
    }
    Some(Action {
        space: action.space,
        detail: (**detail).clone(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards,
        verified_basic_card_set, CardSet,
    };
    use crate::model::{Config, Game, Good, Player};
    use crate::registry::build_default_registry;
    use crate::worker_relocation::PlacementStatus;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C023.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C023.json"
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

    /// A costless occupation whose only effects are passives, so playing it
    /// through the Lessons step needs no fee, no prerequisite roll and no
    /// pending decision. Chosen from the live pool instead of hard-coding
    /// one card id.
    fn occupation_target(set: &CardSet) -> String {
        set.definitions
            .iter()
            .find(|card| {
                card.kind == CardKind::Occupation
                    && card.cost.is_empty()
                    && card.effects.iter().all(|effect| {
                        matches!(effect, CardEffect::Passive { .. })
                    })
            })
            .map(|card| card.id.clone())
            .expect("pool has a costless passive-only occupation")
    }

    /// A 2-player game where seat 0 either has C023 already in the played
    /// area (the B150 `already_played` fixture pattern) or only in hand,
    /// holds the target occupation, and it is seat 0's turn with nobody
    /// placed yet. Returns the game and the target occupation id.
    fn c023_game(with_c023_played: bool, seed: u64) -> (Game, String) {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD_ID).is_some(), "C023 in the 2p pool");
        let target = occupation_target(&set);
        let mut hands = make_hands(&set, 2);
        for hand in hands.iter_mut() {
            hand.retain(|id| id != &target);
        }
        hands[0].push(target.clone());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("2p game with C023 assigned to seat 0");
        if with_c023_played {
            game.cards.hands[0].retain(|id| id != CARD_ID);
            game.cards.undealt.retain(|id| id != CARD_ID);
            game.public.players[0]
                .played_cards
                .retain(|id| id != CARD_ID);
            game.public.players[0].played_cards.push(CARD_ID.to_owned());
        }
        game.public.active_player = 0;
        (game, target)
    }

    fn lessons_action(target: &str) -> Action {
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: target.to_owned(),
            },
        }
    }

    /// One combined C023 turn: Day Laborer first, then the same person
    /// uses Lessons (playing `target`).
    fn combined(target: &str) -> Action {
        Action {
            space: Space::DayLaborer,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(Detail::None),
                payment: ConstructionPayment::JobContractUseLessons {
                    second: Box::new(lessons_action(target)),
                },
            },
        }
    }

    #[test]
    fn c023_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "C023");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MaximumOccupations(0),
                },
                CardEffect::Passive {
                    rule: PassiveRule::JobContract,
                },
            ]
        );
        assert_eq!(FIRST_SPACE, Space::DayLaborer);
        assert_eq!(SECOND_SPACE, Space::Lessons);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C023 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "雇用契約");
        assert_eq!(spec["identity"]["name_en"], "Job Contract");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{"predicate": "occupation_count", "params": {"n": 0}}])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["bga"]["eligibility"],
            serde_json::json!({"2": "yes", "3": "yes", "4": "yes"})
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));
        assert_eq!(spec["review"]["implementation_status"], "tested");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "passive");
        assert_eq!(effect["steps"][0]["operation"], "other");
        assert_eq!(effect["steps"][0]["params"]["kind"], "use_two_spaces_one_person");
        assert_eq!(
            effect["steps"][0]["params"]["spaces"],
            serde_json::json!(["day_laborer", "lessons"])
        );
        assert_eq!(effect["steps"][0]["params"]["order"], "listed");
        assert_eq!(effect["steps"][0]["params"]["requires_both_unoccupied"], true);

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C023 test contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, ["C023-normal", "C023-lessons-taken", "C023-prerequisite"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec ids")
            .iter()
            .map(|id| id.as_str().expect("spec id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn c023_is_auto_collected_and_eligible_at_every_player_count() {
        let collected: Vec<CardDefinition> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == CARD_ID)
            .collect();
        assert_eq!(collected, vec![card_definition()]);
        assert!(verified_band_c_cards().iter().any(|card| card.id == CARD_ID));
        assert!(verified_basic_card_set(2)
            .expect("verified 2p set")
            .definition(CARD_ID)
            .is_none());

        let registry = build_default_registry().expect("default registry builds");
        let reg_card = registry
            .get_by_external(CARD_ID)
            .expect("C023 in default registry");
        assert_eq!(reg_card.review.eligible_at_2, crate::card_pool::Eligibility::Yes);
        assert_eq!(reg_card.review.eligible_at_3, crate::card_pool::Eligibility::Yes);
        assert_eq!(reg_card.review.eligible_at_4, crate::card_pool::Eligibility::Yes);

        for players in [2usize, 3, 4] {
            let set = card_set_for_game(players, true);
            assert!(set.definition(CARD_ID).is_some(), "C023 in the {players}p pool");
            assert!(set.validate(players).is_ok());
        }

        let single = CardSet {
            definitions: vec![card_definition()],
        };
        for players in [2usize, 3, 4] {
            assert!(single.projected_for_players(players).is_ok());
            assert!(
                single.validate(players).is_err(),
                "a one-card set cannot deal full hands"
            );
        }
    }

    #[test]
    fn c023_prerequisite_requires_zero_occupations_played() {
        // Contract C023-prerequisite: playable only while no occupation
        // has been played (printed 「職業を出していない」).
        let set = card_set_for_game(2, true);
        let definition = set.definition(CARD_ID).unwrap();
        let occupation = occupation_target(&set);

        let mut player = Player::new(0, 0);
        assert!(can_play(&set, definition, &player, 1, 0));
        player.played_cards.push(occupation);
        assert!(
            !can_play(&set, definition, &player, 1, 0),
            "one played occupation must block C023"
        );
    }

    #[test]
    fn c023_day_laborer_then_lessons_with_one_person_occupies_both_spaces() {
        // Contract C023-normal: both spaces unoccupied, one person uses
        // Day Laborer then Lessons, and both spaces count as occupied.
        let (mut game, target) = c023_game(true, 2301);
        game.public.players[0].supply.set(Good::Food, 0);
        game.apply(combined(&target))
            .expect("combined C023 turn applies");

        let public = &game.public;
        let player = &public.players[0];
        assert_eq!(
            player.supply.get(Good::Food),
            2,
            "Day Laborer paid 2 food; the costless occupation via Lessons is free"
        );
        assert!(
            player.played_cards.contains(&target),
            "second step played the occupation via Lessons"
        );
        assert_eq!(public.workers_placed[0], 1, "one person, one placement");
        assert_eq!(public.active_player, 1);
        assert!(public.used.contains(&Space::DayLaborer));
        assert!(public.used.contains(&Space::Lessons));
        assert_eq!(public.space_occupants[&Space::DayLaborer], 1);
        assert_eq!(public.space_occupants[&Space::Lessons], 1);
        assert_eq!(
            public.space_occupant_owner[&Space::DayLaborer],
            0,
            "Day Laborer stays occupied by the same person"
        );
        assert_eq!(public.space_occupant_owner[&Space::Lessons], 0);
        assert_eq!(public.space_occupancy_ledger.occupant_count(Space::DayLaborer), 1);
        assert_eq!(public.space_occupancy_ledger.occupant_count(Space::Lessons), 1);
        assert_eq!(public.space_occupancy_ledger.occupants_of(Space::Lessons)[0].player, 0);
        assert!(public.used_by_player[0].contains(&Space::DayLaborer));
        assert!(public.used_by_player[0].contains(&Space::Lessons));
        let record = public
            .round_placement_history
            .records
            .iter()
            .rev()
            .find(|record| record.player == 0)
            .expect("seat 0 placement record");
        assert_eq!(record.space, Space::DayLaborer);
        assert_eq!(
            record.status,
            PlacementStatus::DualOccupied {
                secondary: Space::Lessons
            }
        );
        game.validate().expect("dual occupation leaves a valid state");
    }

    #[test]
    fn c023_plain_day_laborer_keeps_lessons_free() {
        // The printed permission is optional: without the combined
        // wrapper, Day Laborer alone is used and Lessons stays open.
        let (mut game, target) = c023_game(true, 2302);
        game.public.players[0].supply.set(Good::Food, 0);
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("plain Day Laborer applies");

        let public = &game.public;
        assert_eq!(public.players[0].supply.get(Good::Food), 2);
        assert!(!public.players[0].played_cards.contains(&target));
        assert!(public.used.contains(&Space::DayLaborer));
        assert!(!public.used.contains(&Space::Lessons));
        assert_eq!(public.space_occupants[&Space::DayLaborer], 1);
        assert!(!public.space_occupants.contains_key(&Space::Lessons));
        assert_eq!(public.space_occupancy_ledger.occupant_count(Space::Lessons), 0);
        let record = public
            .round_placement_history
            .records
            .iter()
            .rev()
            .find(|record| record.player == 0)
            .expect("seat 0 placement record");
        assert_eq!(record.status, PlacementStatus::Active);
        game.validate().expect("plain use leaves a valid state");
    }

    #[test]
    fn c023_lessons_taken_blocks_the_dual_use_atomically() {
        // Contract C023-lessons-taken: Lessons occupied by another player
        // blocks the double use; the plain Day Laborer use remains.
        let (mut game, target) = c023_game(true, 2303);
        game.commit_worker_placement(1, Space::Lessons);
        game.public.active_player = 0;
        let before = game.public.clone();
        assert!(
            game.apply(combined(&target)).is_err(),
            "occupied Lessons rejects the combined dual use"
        );
        assert_eq!(game.public, before, "rejection leaves the state untouched");

        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("plain Day Laborer still applies");
        assert!(game.public.used.contains(&Space::DayLaborer));
        assert_eq!(
            game.public.space_occupants[&Space::Lessons],
            1,
            "Lessons still holds only seat 1's person"
        );
        assert_eq!(game.public.space_occupant_owner[&Space::Lessons], 1);
        game.validate().expect("state stays valid");
    }

    #[test]
    fn c023_combined_action_requires_c023_in_play() {
        let (mut game, target) = c023_game(false, 2304);
        let before = game.public.clone();
        assert!(
            game.apply(combined(&target)).is_err(),
            "wrapper without C023 in play rejects"
        );
        assert_eq!(game.public, before);
    }

    #[test]
    fn c023_second_step_cannot_chain_another_dual_use() {
        // One combined action is one person's turn: a follow-up step
        // carrying its own C023 wrapper is refused.
        let (mut game, target) = c023_game(true, 2305);
        let chained_second = combined(&target);
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(Detail::None),
                payment: ConstructionPayment::JobContractUseLessons {
                    second: Box::new(chained_second),
                },
            },
        };
        let before = game.public.clone();
        assert!(game.apply(action).is_err(), "chained dual use rejects");
        assert_eq!(game.public, before);
    }

    #[test]
    fn c023_second_action_on_wrong_space_is_rejected_atomically() {
        let (mut game, _) = c023_game(true, 2306);
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::WithConstructionPayment {
                detail: Box::new(Detail::None),
                payment: ConstructionPayment::JobContractUseLessons {
                    second: Box::new(Action {
                        space: Space::Forest,
                        detail: Detail::None,
                    }),
                },
            },
        };
        let before = game.public.clone();
        assert!(game.apply(action).is_err(), "second step must be Lessons");
        assert_eq!(game.public, before);
    }

    #[test]
    fn c023_lessons_step_with_unheld_occupation_is_rejected_atomically() {
        let (mut game, target) = c023_game(true, 2307);
        game.cards.hands[0].retain(|id| id != &target);
        let before = game.public.clone();
        assert!(
            game.apply(combined(&target)).is_err(),
            "Lessons cannot play an occupation that is not in hand"
        );
        assert_eq!(game.public, before);
    }

    #[test]
    fn c023_normal_action_without_wrapper_is_not_a_dual_use() {
        // Parsing helpers: plain actions carry neither step.
        let (_, target) = c023_game(true, 2308);
        let plain = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        assert!(second_action(&plain).is_none());
        assert!(first_step(&plain).is_none());
        assert_eq!(first_step(&combined(&target)), Some(plain_action()));
        assert_eq!(second_action(&combined(&target)), Some(lessons_action(&target)));
    }

    fn plain_action() -> Action {
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        }
    }

    #[test]
    fn c023_game_save_and_reload_round_trips_after_dual_use() {
        let (mut game, target) = c023_game(true, 2309);
        game.public.players[0].supply.set(Good::Food, 0);
        game.apply(combined(&target))
            .expect("combined C023 turn applies");
        let before = game.state_hash();
        let saved = game.save_json().expect("save");
        let restored: Game = serde_json::from_str(&saved).expect("deserialize");
        assert_eq!(restored.state_hash(), before);
        assert_eq!(restored.integrity_hash(), game.integrity_hash());
    }
}
