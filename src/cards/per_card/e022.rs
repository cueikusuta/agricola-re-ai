// E022 ゲストルーム (Guest Room) - per-card definition (Issue #3603).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (//! ) fail with E0753.
//
// Printed text (ledger card_text in data/bga-card-base-ledger.csv):
// 「すぐにあなたのストックの食料を好きな数だけこのカードの上に置く。各ラウンドに
// 1度、このカードの上の食料1を捨てることで、あなたのストックの人物1人を配置でき
// る。」 Identity: minor improvement, cost 4 wood + 1 reed, no prerequisite,
// 0 printed points, played area (data/bga-card-specs/E022.json).
//
// Half 1 - on play, any amount of supply food onto the card. The amount is the
// owner's choice, so the post-work AfterCardPlay scan in `engine::card_hooks`
// pauses on a `PendingKind::ChooseGain` offer built by
// `e022_food_on_card_decision` below (one option per amount 0..=supply);
// `model::pending_resume` moves the chosen amount from the supply onto the
// card's own counter (`public.card_accumulations`) instead of gaining it. The
// play executor cannot pause (Issue #268), so the offer rides the post-work
// scan exactly like E138/E148, and the resume walk in
// `model::pending_resume::post_work` re-derives it from the same builder.
//
// Half 2 - once per round, discard 1 food from this card to place 1 person
// from the personal supply. Modelled as V10 Anytime (OncePerRound) with the
// new tail variant `AnytimeActionKind::SpendCardCounterForTemporaryWorker`;
// the person is the V05 round-only guest of E093/E125 (`work_quota += 1` plus
// a `ReturnToSupply` ledger entry): `Player::family`, harvest feeding and
// family-size scoring stay untouched, and one use needs a person token still
// in the supply (family < 5).
//
// Sources: printed text; Revised Edition Compendium v4.1 (unofficial);
// BGA card wiki https://agricola.cloudfree.jp/?p=2731 (unofficial, updated
// 2024-10-10); BGA forum https://sl.boardgamearena.com/forum/viewtopic.php?p=256451
// (platform-official, confirms the card may be used in the round it is played)
// and the official BGA game help ban list (E022 is banned in ranked play).
// The remaining approximations (exact once-per-round timing window, the
// guest's harvest feeding wording) stay in the spec JSON `review` block.

use crate::cards::{
    AnytimeActionKind, AnytimeFrequency, AnytimeSpec, AnytimeWindowKind, CardDefinition, CardEffect,
    CardKind, CommitBoundary, PostPlayDestination,
};
use crate::model::Good;

pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E022".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 4), (Good::Reed, 1)],
        points: 0,
        effects: vec![CardEffect::Anytime(AnytimeSpec {
            allowed_windows: vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork,
            ],
            frequency: AnytimeFrequency::OncePerRound,
            commit_boundary: CommitBoundary::HardCommitImmediate,
            triggers_downstream: false,
            action: AnytimeActionKind::SpendCardCounterForTemporaryWorker {
                good: Good::Food,
                cost: 1,
            },
        })],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::e022_food_on_card_decision;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, verified_basic_card_set,
        AnytimeActionKind, AnytimeFrequency, AnytimeWindowKind, CardEffect, CardKind,
        CommitBoundary, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{GainOption, PendingKind, PendingResolution, Transition};
    use crate::registry::build_default_registry;
    use crate::worker_placement_ops::{
        seat_temporary_workers_remaining, TemporaryWorkerReturnPolicy,
    };

    const CARD: &str = "E022";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E022.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E022.json"
    ));

    fn food_on_card(game: &Game, seat: usize) -> u32 {
        game.public
            .card_accumulations
            .get(&seat)
            .and_then(|cards| cards.get(CARD))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or(0)
    }

    fn put_food_on_card(game: &mut Game, seat: usize, amount: u32) {
        game.public
            .card_accumulations
            .entry(seat)
            .or_default()
            .entry(CARD.to_owned())
            .or_default()
            .insert(Good::Food, amount);
    }

    fn use_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: CARD.to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    /// Full dealt game whose pool contains E022, with E022 moved from a hand to
    /// seat 0's played area and seat 0 to act (E134's `any_game` shape).
    fn any_game() -> Game {
        let set = card_set_for_game(2, true);
        assert!(set.definition(CARD).is_some(), "E022 is in the 2p pool");
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 3603,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("E022 deal");
        let mut pool = std::mem::take(&mut game.cards.undealt);
        for hand in &mut game.cards.hands {
            pool.append(hand);
        }
        pool.retain(|id| id != CARD);
        game.cards.undealt = pool;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != CARD);
        }
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.active_player = 0;
        game.public.start_player = 0;
        game
    }

    /// Two-player game at the opening of round 1, seat 0 to act and holding
    /// E022 in an otherwise official 7+7 hand (E125's fixture shape).
    fn playable_game(seed: u64) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool: Vec<String> = Vec::new();
            let mut filler: Vec<String> = Vec::new();
            for card in set.definitions.iter().filter(|card| card.kind == kind) {
                if card.id == CARD {
                    pool.push(card.id.clone());
                } else {
                    filler.push(card.id.clone());
                }
            }
            pool.extend(filler);
            for (hand, dealt) in hands.iter_mut().zip(pool.chunks(7)) {
                hand.extend_from_slice(dealt);
            }
        }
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
        .expect("E022 scenario setup");
        assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        assert_eq!(game.public.active_player, 0, "seat 0 acts first");
        let owner = &mut game.public.players[0];
        owner.supply.wood = 4;
        owner.supply.reed = 1;
        owner.supply.food = 4;
        game
    }

    fn play_e022(game: &mut Game) -> Transition {
        game.apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        })
        .expect("E022 play applies")
    }

    #[test]
    fn e022_definition_matches_ledger_spec_and_contract() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 4), (Good::Reed, 1)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(def.effects.len(), 1);
        let CardEffect::Anytime(spec) = &def.effects[0] else {
            panic!("E022 must carry a V10 Anytime effect");
        };
        assert_eq!(def.effects[0].public_tag(), "anytime");
        assert_eq!(spec.frequency, AnytimeFrequency::OncePerRound);
        assert_eq!(spec.commit_boundary, CommitBoundary::HardCommitImmediate);
        assert!(!spec.triggers_downstream);
        assert_eq!(
            spec.allowed_windows,
            vec![
                AnytimeWindowKind::OwnTurnBeforeWork,
                AnytimeWindowKind::OwnTurnAfterWork
            ]
        );
        assert_eq!(
            spec.action,
            AnytimeActionKind::SpendCardCounterForTemporaryWorker {
                good: Good::Food,
                cost: 1
            }
        );
        let spec_json: serde_json::Value = serde_json::from_str(SPEC).expect("E022 spec JSON");
        assert_eq!(spec_json["card_id"], CARD);
        assert_eq!(spec_json["identity"]["kind"], "minor_improvement");
        assert_eq!(spec_json["play"]["printed_points"], 0);
        assert_eq!(spec_json["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(
            spec_json["play"]["cost"],
            serde_json::json!([
                { "good": "wood", "amount": 4 },
                { "good": "reed", "amount": 1 }
            ])
        );
        assert_eq!(spec_json["post_play"]["destination"], "played_area");
        assert_eq!(spec_json["review"]["implementation_status"], "tested");
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E022 test contract");
        let ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            ids,
            vec![
                "E022-normal",
                "E022-use",
                "E022-empty",
                "E022-no-supply-person"
            ]
        );
        let recorded: Vec<&str> = spec_json["review"]["test_case_ids"]
            .as_array()
            .expect("test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(recorded, ids, "spec and contract agree on the cases");
    }

    #[test]
    fn e022_is_collected_and_registered() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "exactly one per-card E022 definition"
        );
        assert!(verified_band_a_cards().iter().any(|card| card.id == CARD));
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_some(),
                "E022 is dealt into the {players}-player pool"
            );
        }
        let registry = build_default_registry().expect("registry builds");
        let card = registry.get_by_external(CARD).expect("E022 is registered");
        assert_eq!(card.to_card_definition(), card_definition());
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn e022_real_saved_food_reserve_must_match_logged_replay() {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hands = vec![Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            if let Some(index) = pool.iter().position(|id| id == CARD) {
                pool.swap(0, index);
            }
            for (hand, dealt) in hands.iter_mut().zip(pool.chunks(7)) {
                hand.extend_from_slice(dealt);
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3605,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::ReedBank,
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0].supply.get(Good::Wood) >= 4);
        assert!(game.public.players[0].supply.get(Good::Reed) >= 1);
        let food_before = game.public.players[0].supply.food;
        assert!(food_before >= 1);
        let Transition::Paused(pending) = play_e022(&mut game) else {
            panic!("real E022 play must offer food placement");
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = pending.kind
        else {
            panic!("expected E022 food placement");
        };
        assert_eq!(source_card, CARD);
        let choice = GainOption {
            good: Good::Food,
            amount: 1,
        };
        assert!(options.contains(&choice));
        game.resolve_pending_and_resume(PendingResolution::ChooseGain { chosen: choice })
            .unwrap();
        assert_eq!(food_on_card(&game, 0), 1);
        assert!(game.public.players[0].supply.food >= food_before - 1);
        let saved = game.save_json().unwrap();
        assert_eq!(Game::load_json(&saved).unwrap().public, game.public);

        let mut forged = game.clone();
        *forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut(CARD)
            .unwrap()
            .get_mut(&Good::Food)
            .unwrap() = 2;
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E022 food reserve"), "{error}");
    }

    #[test]
    fn e022_real_saved_guest_round_use_must_match_logged_replay() {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hands = vec![Vec::new(), Vec::new()];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut pool: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            if let Some(index) = pool.iter().position(|id| id == CARD) {
                pool.swap(0, index);
            }
            for (hand, dealt) in hands.iter_mut().zip(pool.chunks(7)) {
                hand.extend_from_slice(dealt);
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3606,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        for space in [
            Space::Forest,
            Space::DayLaborer,
            Space::ReedBank,
            Space::ClayPit,
            Space::Forest,
            Space::DayLaborer,
        ] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
        assert!(game.public.players[0].supply.get(Good::Wood) >= 4);
        assert!(game.public.players[0].supply.get(Good::Reed) >= 1);
        let food_before = game.public.players[0].supply.food;
        assert!(food_before >= 2);
        let Transition::Paused(pending) = play_e022(&mut game) else {
            panic!("real E022 play must offer food placement");
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = pending.kind
        else {
            panic!("expected E022 food placement");
        };
        assert_eq!(source_card, CARD);
        let choice = GainOption {
            good: Good::Food,
            amount: 2,
        };
        assert!(options.contains(&choice));
        game.resolve_pending_and_resume(PendingResolution::ChooseGain { chosen: choice })
            .unwrap();
        assert_eq!(food_on_card(&game, 0), 2);
        assert!(game.public.players[0].supply.food >= food_before - 2);
        assert_eq!(game.public.active_player, 1);
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.active_player, 0);
        assert!(game.legal_anytime_actions(0).contains(&use_action()));
        let family = game.public.players[0].family;
        game.apply_free(0, use_action()).unwrap();
        assert_eq!(food_on_card(&game, 0), 1);
        assert_eq!(game.public.work_quota[0], family + 1);
        assert_eq!(game.public.card_uses.get(CARD), Some(&1));
        assert!(!game.legal_anytime_actions(0).contains(&use_action()));
        let saved = game.save_json().unwrap();
        let loaded = Game::load_json(&saved).unwrap();
        assert_eq!(loaded.public, game.public);
        assert!(!loaded.legal_anytime_actions(0).contains(&use_action()));

        let mut forged = game.clone();
        assert_eq!(forged.public.card_uses.remove(CARD), Some(1));
        assert!(forged.legal_anytime_actions(0).contains(&use_action()));
        assert_eq!(forged.state_hash(), game.state_hash());
        assert_ne!(forged.integrity_hash(), game.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E022 round use"), "{error}");
    }

    #[test]
    fn e022_on_play_places_the_chosen_amount_of_food_on_the_card() {
        let mut game = playable_game(3603);
        let transition = play_e022(&mut game);
        let Transition::Paused(pending) = transition else {
            panic!("the on-play food placement must pause for the amount choice");
        };
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &pending.kind
        else {
            panic!("E022 must pause on a ChooseGain food-amount offer");
        };
        assert_eq!(source_card, CARD);
        let available = game.public.players[0].supply.food;
        assert_eq!(available, 4, "the play cost no food");
        let food_options: Vec<u32> = options
            .iter()
            .filter(|option| option.good == Good::Food)
            .map(|option| option.amount)
            .collect();
        assert_eq!(
            food_options,
            (0..=available).collect::<Vec<u32>>(),
            "every amount up to the supply is offered"
        );
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "the pause happens after the card entered the played area"
        );
        game.resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 4,
            },
        })
        .expect("E022 amount resolves");
        assert_eq!(food_on_card(&game, 0), 4);
        assert_eq!(game.public.players[0].supply.food, 0);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert!(!game.has_pending(), "the resume walk finishes the action");
    }

    #[test]
    fn e022_on_play_accepts_placing_nothing() {
        let mut game = playable_game(3604);
        assert!(matches!(play_e022(&mut game), Transition::Paused(_)));
        game.resolve_pending_and_resume(PendingResolution::ChooseGain {
            chosen: GainOption {
                good: Good::Food,
                amount: 0,
            },
        })
        .expect("placing nothing resolves");
        assert_eq!(game.public.players[0].supply.food, 4);
        assert_eq!(food_on_card(&game, 0), 0);
        assert!(
            !game
                .public
                .card_accumulations
                .get(&0)
                .is_some_and(|cards| cards.contains_key(CARD)),
            "place 0 writes no zero counter"
        );
    }

    #[test]
    fn e022_guest_worker_uses_one_stored_food_for_one_placement() {
        let mut game = any_game();
        put_food_on_card(&mut game, 0, 2);
        let family = game.public.players[0].family;
        assert_eq!(game.public.work_quota[0], family);
        assert!(game.legal_anytime_actions(0).contains(&use_action()));
        game.apply_free_with_transition(0, use_action())
            .expect("guest placement");
        assert_eq!(food_on_card(&game, 0), 1, "one food left the card");
        assert_eq!(game.public.work_quota[0], family + 1);
        assert_eq!(game.public.players[0].family, family, "no family growth");
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
        let granted = &game.public.temporary_workers[&0];
        assert_eq!(granted.len(), 1);
        assert_eq!(granted[0].0, CARD);
        assert_eq!(granted[0].1, TemporaryWorkerReturnPolicy::ReturnToSupply);
        assert!(
            !game.legal_anytime_actions(0).contains(&use_action()),
            "once per round"
        );
        assert!(
            game.apply_free(0, use_action()).is_err(),
            "a second use in the same round is refused"
        );
    }

    #[test]
    fn e022_guest_worker_requires_stored_food() {
        let mut game = any_game();
        assert!(!game.legal_anytime_actions(0).contains(&use_action()));
        let before = game.public.players[0].clone();
        assert!(game.apply_free(0, use_action()).is_err());
        assert_eq!(game.public.players[0], before);
        assert_eq!(game.public.work_quota[0], game.public.players[0].family);
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);
    }

    #[test]
    fn e022_guest_worker_requires_a_person_in_the_supply() {
        let mut game = any_game();
        put_food_on_card(&mut game, 0, 2);
        game.public.players[0].family = crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS;
        game.public.work_quota[0] = crate::worker_placement_t3_ops::MAX_FAMILY_MEMBERS;
        assert!(
            !game.legal_anytime_actions(0).contains(&use_action()),
            "with every person in the family nothing is left to place"
        );
        assert!(game.apply_free(0, use_action()).is_err());
        assert_eq!(food_on_card(&game, 0), 2);
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);
    }

    #[test]
    fn e022_guest_worker_is_round_only() {
        let mut game = any_game();
        put_food_on_card(&mut game, 0, 2);
        let family = game.public.players[0].family;
        game.apply_free(0, use_action())
            .expect("guest placement in this round");
        assert_eq!(game.public.work_quota[0], family + 1);
        game.start_round().expect("the next round opens");
        assert_eq!(game.public.players[0].family, family);
        assert_eq!(
            game.public.work_quota[0], family,
            "the guest does not stay in the quota"
        );
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);
        assert_eq!(food_on_card(&game, 0), 1, "stored food stays on the card");
        assert!(
            game.legal_anytime_actions(0).contains(&use_action()),
            "the once-per-round limit resets with the new round"
        );
    }

    #[test]
    fn e022_decision_builder_offers_every_amount_and_skips_an_empty_supply() {
        let mut game = any_game();
        game.public.players[0].supply.food = 3;
        let decision = e022_food_on_card_decision(&game.public.players[0], 0)
            .expect("food in supply offers the placement");
        assert_eq!(decision.player, 0);
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &decision.kind
        else {
            panic!("unexpected decision kind");
        };
        assert_eq!(source_card, CARD);
        assert_eq!(options.len(), 4);
        assert_eq!(
            options.iter().map(|option| option.amount).collect::<Vec<u32>>(),
            vec![0, 1, 2, 3]
        );
        assert!(options.iter().all(|option| option.good == Good::Food));
        game.public.players[0].supply.food = 0;
        assert!(
            e022_food_on_card_decision(&game.public.players[0], 0).is_none(),
            "no food means the only answer would be place 0"
        );
    }
}
