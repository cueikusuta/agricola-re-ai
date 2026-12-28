// C097 種子研究者 (Seed Researcher) - per-card definition (Issue #3590).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};
use crate::returning_home::ReturningHomeGainCondition;

/// Returns the CardDefinition for C097 種子研究者 (Seed Researcher).
///
/// Occupation, no individual cost, no prerequisite, 0 printed points, no ban
/// (ledger `data/bga-card-base-ledger.csv` row C097, the source of truth).
/// Printed effect (ledger `card_text`): 「アクションスペース「小麦の種」と
/// 「野菜の種」の両方からいずれかの人物が戻るたび食料2を得る。さらに、コスト
/// なしで職業1を出すことができる。」
///
/// Two effects, both owned by the returning-home machinery:
///
/// 1. The mandatory 2 food. The printed 「両方から…戻るたび」 is expressed with
///    the existing `ReturningHomeGainIf` condition
///    `BothSpacesOccupied { GrainSeeds, VegetableSeeds }` (the A141 カブ農家
///    shape), evaluated at `ReturningHomeStart` while the round's occupants
///    are still on the board. Any player's people count; the owner does not
///    have to have used either space (spec `data/bga-card-specs/C097.json`
///    cases `C097-both-seeds-any-player` and `C097-own-both-spaces`; the
///    third-party BGA wiki page the spec cites says the same, and the
///    BoardGameGeek rules thread of 2021-10-18 confirms that a pair filled by
///    two different players counts).
/// 2. The optional fee-0 occupation play. The offer reuses the same pair
///    condition through
///    `CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied`, which
///    `returning_home::seed_pair_free_occupation_effects` schedules in the
///    shared AfterReturningHome offer window (the D097 無心する学生 /
///    D018 蒸気鋤 window) on the existing fee-0
///    `ReturningHomeOp::NightSchoolOccupation` op. The headless path declines
///    the printed 「できる」; accepting runs the canonical
///    `play_occupation_with_fee(..., 0, ...)` helper, so the play still counts
///    as an occupation played (spec case `C097-decline-free-occupation`).
///
/// Timing note: the offer window is `AfterReturningHome` (after the real
/// worker-return boundary, strictly before the harvest) rather than the
/// per-worker `WorkerReturning` step, because that is the only returning-home
/// window the engine can pause for a player decision in. Both halves still
/// resolve inside the same returning-home phase, before any harvest action.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C097".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::ReturningHomeGainIf {
                condition: ReturningHomeGainCondition::BothSpacesOccupied {
                    first: Space::GrainSeeds,
                    second: Space::VegetableSeeds,
                },
                good: Good::Food,
                amount: 2,
            },
            CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied {
                first: Space::GrainSeeds,
                second: Space::VegetableSeeds,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::model::{Config, Game, Good, Space};
    use crate::pending::{Continuation, Transition};
    use crate::returning_home::{
        apply_returning_home_resolution, execute_returning_home_queue,
        is_fee_zero_free_occupation_offer, resume_returning_home_continuation, scheduled_gains,
        seed_pair_free_occupation_effects, ReturningHomeGainCondition, ReturningHomeOp,
        ReturningHomeStage,
    };

    const CARD: &str = "C097";
    /// The zero-cost, effect-free occupation the fee-0 play targets.
    const SCEN_OCC: &str = "C097_SCEN_OCC";

    fn definition_for(id: &str) -> CardDefinition {
        if id == CARD {
            return card_definition();
        }
        // Scenario cards are inert: no cost, no points, no effects, so every
        // food movement in these tests is attributable to C097 itself.
        let kind = if id.starts_with("C097_SCEN_OCC") {
            CardKind::Occupation
        } else {
            CardKind::MinorImprovement
        };
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// A 2-player game on a synthetic set (C097 + inert scenario cards). Both
    /// hands carry seven occupations and seven minor improvements, so
    /// `CardSet::validate(2)` and the explicit-hand setup hold. C097 itself
    /// starts in seat 0's played area: these tests target the returning-home
    /// halves, not the generic occupation play path.
    fn scenario_game() -> Game {
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(SCEN_OCC.to_owned());
        for offset in 0..6 {
            hands[0].push(format!("C097_SCEN_OCC_0_{offset}"));
        }
        for offset in 0..7 {
            hands[0].push(format!("C097_SCEN_MIN_0_{offset}"));
        }
        for offset in 0..7 {
            hands[1].push(format!("C097_SCEN_OCC_1_{offset}"));
        }
        for offset in 0..7 {
            hands[1].push(format!("C097_SCEN_MIN_1_{offset}"));
        }
        let mut definitions = vec![definition_for(CARD), definition_for(SCEN_OCC)];
        for offset in 0..6 {
            definitions.push(definition_for(&format!("C097_SCEN_OCC_0_{offset}")));
        }
        for offset in 0..7 {
            definitions.push(definition_for(&format!("C097_SCEN_OCC_1_{offset}")));
        }
        for offset in 0..7 {
            definitions.push(definition_for(&format!("C097_SCEN_MIN_0_{offset}")));
        }
        for offset in 0..7 {
            definitions.push(definition_for(&format!("C097_SCEN_MIN_1_{offset}")));
        }
        let set = CardSet { definitions };
        set.validate(2).expect("C097 scenario set validates");
        let config = Config {
            players: 2,
            seed: 97,
            additional_action_space_enabled: false,
        };
        let mut game =
            Game::with_cards_and_hands_with_start_player(config, set, hands, 0).expect("setup");
        game.public.players[0].played_cards.push(CARD.to_owned());
        game
    }

    /// Marks `space` as used by `owner` this round in every ledger the
    /// returning-home machinery can read: the occupancy map the pair
    /// condition inspects, the used-space set, and the placement record.
    fn occupy(game: &mut Game, owner: usize, space: Space, ordinal: u8) {
        game.public.used.insert(space);
        *game.public.space_occupants.entry(space).or_default() += 1;
        game.public
            .returning_home
            .record_worker_placement(owner, space, ordinal, 2, true);
    }

    fn food(game: &Game, owner: usize) -> u32 {
        game.public.players[owner].supply.get(Good::Food)
    }

    #[test]
    fn c097_definition_matches_the_ledger_and_joins_every_player_count() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no individual cost");
        assert_eq!(card.points, 0, "no printed points");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        let pair = ReturningHomeGainCondition::BothSpacesOccupied {
            first: Space::GrainSeeds,
            second: Space::VegetableSeeds,
        };
        let expected = vec![
            CardEffect::ReturningHomeGainIf {
                condition: pair,
                good: Good::Food,
                amount: 2,
            },
            CardEffect::ReturningHomeFreeOccupationIfBothSpacesOccupied {
                first: Space::GrainSeeds,
                second: Space::VegetableSeeds,
            },
        ];
        assert_eq!(card.effects, expected);
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found = set.definition(CARD).expect("C097 is in the pool");
            assert_eq!(found.effects, card.effects);
            assert_eq!(found.cost, card.cost);
            assert_eq!(found.kind, CardKind::Occupation);
        }
    }

    #[test]
    fn c097_both_seed_spaces_held_by_others_gain_two_food() {
        let mut game = scenario_game();
        let before = food(&game, 0);
        // Neither space belongs to the owner: seat 1 filled both.
        occupy(&mut game, 1, Space::GrainSeeds, 1);
        occupy(&mut game, 1, Space::VegetableSeeds, 2);

        let stage = ReturningHomeStage::ReturningHomeStart;
        let effects = scheduled_gains(&game, stage);
        assert_eq!(effects.len(), 1, "C097 schedules one gain");
        assert_eq!(effects[0].card_id, CARD);
        assert_eq!(effects[0].owner, 0);
        assert_eq!(
            effects[0].op,
            ReturningHomeOp::GainIf {
                condition: ReturningHomeGainCondition::BothSpacesOccupied {
                    first: Space::GrainSeeds,
                    second: Space::VegetableSeeds,
                },
                good: Good::Food,
                amount: 2,
            }
        );
        let transition = execute_returning_home_queue(&mut game, stage, effects)
            .expect("the mandatory gain never pauses");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(food(&game, 0), before + 2);

        // The optional half is offered in the same phase: one fee-0 offer,
        // capped to once per round.
        let offers = seed_pair_free_occupation_effects(&game);
        assert_eq!(offers.len(), 1);
        assert_eq!(offers[0].card_id, CARD);
        assert_eq!(offers[0].stage, ReturningHomeStage::AfterReturningHome);
        assert_eq!(offers[0].max_per_round, Some(1));
        assert!(matches!(
            offers[0].op,
            ReturningHomeOp::NightSchoolOccupation { food_cost: 0, .. }
        ));
    }

    #[test]
    fn c097_one_seed_space_only_gains_nothing_and_offers_nothing() {
        let mut game = scenario_game();
        let before = food(&game, 0);
        occupy(&mut game, 0, Space::GrainSeeds, 1);

        let stage = ReturningHomeStage::ReturningHomeStart;
        let effects = scheduled_gains(&game, stage);
        assert_eq!(effects.len(), 1, "the gain is collected, then gated");
        let transition = execute_returning_home_queue(&mut game, stage, effects)
            .expect("the gated condition never pauses");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(food(&game, 0), before, "one space is not the pair");
        assert!(seed_pair_free_occupation_effects(&game).is_empty());
    }

    /// Runs the whole returning-home pipeline (`ReturningHomeStart` ->
    /// `WorkerReturning` -> `DuringReturningHome` -> `AfterReturningHome`)
    /// with the interactive offer window open, exactly as the engine does
    /// when a played card can pause there.
    fn pause_at_seed_offer() -> Game {
        let mut game = scenario_game();
        occupy(&mut game, 0, Space::GrainSeeds, 1);
        occupy(&mut game, 1, Space::VegetableSeeds, 2);
        game.public.round = 3;
        game.public.workers_placed = game.public.work_quota.clone();
        // Seat 0 normally starts with food; zero it so the only food in these
        // two tests is the printed 2 from C097.
        game.public.players[0].supply.set(Good::Food, 0);
        let transition = game.pause_at_night_school().expect("stages run");
        let pending = match transition {
            Some(Transition::Paused(pending)) => *pending,
            _ => panic!("the C097 offer pauses the round"),
        };
        assert!(is_fee_zero_free_occupation_offer(&pending));
        assert_eq!(pending.player, 0);
        assert_eq!(pending.context["effect"]["card_id"], CARD);
        assert_eq!(food(&game, 0), 2, "the mandatory half already applied");
        game
    }

    fn answer(game: &mut Game, payload: serde_json::Value) -> Transition {
        let pending = game.pending().expect("paused offer").clone();
        let cont = match pending.continuation.clone() {
            Continuation::ReturningHome(cont) => *cont,
            _ => panic!("expected a returning-home continuation"),
        };
        game.pending = None;
        apply_returning_home_resolution(game, &pending, &payload).expect("applies");
        resume_returning_home_continuation(game, cont).expect("the queue resumes")
    }

    #[test]
    fn c097_offer_plays_one_occupation_without_paying_the_fee() {
        let mut game = pause_at_seed_offer();
        let hand_before = game.cards.hands[0].len();
        let played_before = game.public.players[0].played_cards.len();
        let food_before = food(&game, 0);

        let payload = serde_json::json!({ "action": "choose_option", "index": 0 });
        let transition = answer(&mut game, payload);
        assert_eq!(transition, Transition::Completed);
        assert_eq!(game.cards.hands[0].len(), hand_before - 1);
        let played = &game.public.players[0].played_cards;
        assert_eq!(played.len(), played_before + 1);
        assert!(played.iter().any(|id| id == SCEN_OCC));
        assert_eq!(food(&game, 0), food_before, "the fee is waived");
    }

    #[test]
    fn c097_declined_offer_keeps_the_hand_and_the_two_food() {
        let mut game = pause_at_seed_offer();
        let hand_before = game.cards.hands[0].clone();
        let played_before = game.public.players[0].played_cards.len();
        let food_before = food(&game, 0);

        let payload = serde_json::json!({ "action": "decline" });
        let transition = answer(&mut game, payload);
        assert_eq!(transition, Transition::Completed);
        assert_eq!(game.cards.hands[0], hand_before, "hand untouched");
        let played = game.public.players[0].played_cards.len();
        assert_eq!(played, played_before);
        assert_eq!(food(&game, 0), food_before, "the 2 food stays gained");
    }

    #[test]
    fn c097_headless_return_home_gains_the_food_and_never_offers() {
        let mut game = scenario_game();
        occupy(&mut game, 0, Space::GrainSeeds, 1);
        occupy(&mut game, 1, Space::VegetableSeeds, 2);
        let before = food(&game, 0);
        let hand_before = game.cards.hands[0].clone();

        game.run_pre_harvest_returning_home_stages()
            .expect("the headless pipeline runs");
        assert!(!game.has_pending(), "the headless path never offers");
        assert_eq!(food(&game, 0), before + 2);
        assert_eq!(game.cards.hands[0], hand_before);
        assert!(game.public.returning_home.workers_returned);
        let home = &game.public.returning_home;
        assert!(home.is_stage_completed(ReturningHomeStage::AfterReturningHome));
    }
}
