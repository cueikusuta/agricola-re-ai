// C155 食料供給人 (Food Distributor) - per-card definition (Issue #3500).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv C155, confirmed by
// data/bga-card-specs/C155.json and docs/rule-decisions.md):
//   「このカードを出したとき、すぐに小麦1を得て、このラウンドの帰宅フェイズの
//    開始時に、占有されているアクションスペースカードと同じ数の食料を得る。」
// Immediately gain 1 grain when played; at the start of the returning-home
// phase of that play round only, gain 1 food per occupied Round 1-14 action
// space card (any player's people, 1 per occupied card; base/extension spaces
// and Lessons excluded).
//
// Cost: none, no prerequisite, 0 printed points, 4-player only
// (spec bga.eligibility 2=no / 3=no / 4=yes).
//
// Mechanism: the immediate grain uses the existing
// `CardEffect::OnPlayGain { good: Grain, amount: 1 }`. The returning-home
// food gain rides the #633 returning-home foundation at
// `ReturningHomeStage::ReturningHomeStart` via `returning_home::scheduled_gains`
// (card-id hook `c155_food_distributor_op`), which reads
// `ReturningHomeContext::card_played_this_round(owner, "C155")` and
// `occupied_round_action_space_card_count()` and schedules a single
// `ReturningHomeOp::Gain` with `max_per_round: Some(1)`. This keeps the
// `CardEffect` enum closed for exhaustive matches (C140 precedent) and uses
// the planned capability mapping in docs/returning-home-foundation.md §2.
//
// Spec: data/bga-card-specs/C155.json. Test contract:
// data/bga-card-tests/C155.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C155 食料供給人 (Food Distributor).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C155".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Grain,
            amount: 1,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, verified_band_c_cards, CardEffect,
        CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::pending::Transition;
    use crate::returning_home::{
        execute_returning_home_queue, scheduled_gains, ReturningHomeOp, ReturningHomeStage,
    };
    use std::collections::BTreeMap;

    const CARD: &str = "C155";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C155.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C155.json"
    ));

    // ---- definition / spec / contract -------------------------------------

    #[test]
    fn c155_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no occupation cost");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1,
            }],
            "the on-play half is the immediate +1 grain; the returning-home half is wired by returning_home::scheduled_gains"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C155 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "食料供給人");
        assert_eq!(spec["identity"]["name_en"], "Food Distributor");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        for players in ["2", "3", "4"] {
            let expected = if players == "4" { "yes" } else { "no" };
            assert_eq!(spec["bga"]["eligibility"][players], expected);
        }
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        assert_eq!(spec["effects"][0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"],
            serde_json::json!({ "good": "grain", "amount": 1 })
        );
        assert_eq!(spec["effects"][1]["trigger"], "returning_home_phase");
        assert_eq!(
            spec["effects"][1]["conditions"][0]["predicate"],
            "played_this_round"
        );
        assert_eq!(spec["effects"][1]["steps"][0]["params"]["good"], "food");
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"]["amount"]["args"],
            serde_json::json!([
                "occupied_action_space_card_count",
                "round_1_to_14_any_player"
            ])
        );
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C155 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids);
        assert_eq!(
            contract,
            vec![
                "C155-normal",
                "C155-counts-round-cards-any-player",
                "C155-no-trigger-next-round"
            ]
        );
    }

    #[test]
    fn c155_is_collected_and_eligible_only_in_four_player_pool() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs collects c155.rs exactly once"
        );
        assert!(
            verified_band_c_cards().iter().any(|card| card.id == CARD),
            "the C-band chain registers C155"
        );
        assert!(
            card_set_for_game(4, true).definition(CARD).is_some(),
            "C155 is in the 4-player deal pool"
        );
        for players in [2, 3] {
            assert!(
                card_set_for_game(players, true).definition(CARD).is_none(),
                "C155 is not in the {players}-player deal pool"
            );
        }
    }

    #[test]
    fn c155_on_play_grants_one_grain_in_the_boardless_projection() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut player = Player::new(0, 0);
        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("C155 has no cost or prerequisite");
        assert!(hand.is_empty());
        assert!(player.played_cards.contains(&CARD.to_string()));
        assert_eq!(player.supply.get(Good::Grain), 1, "immediate +1 grain");
        assert_eq!(player.supply.get(Good::Food), 0, "no food on play");
    }

    // ---- live-engine fixture ----------------------------------------------

    /// Four-player game (C155's printed eligibility) with deterministic hands:
    /// seat 0 holds C155, seat 1 holds A016 (free minor used to occupy the
    /// Round 1 action space card without a market purchase). All other cards
    /// are padded to 7 occupations + 7 minors so the dealt pool stays valid.
    fn c155_game() -> Game {
        let set = card_set_for_game(4, true);
        assert!(set.definition(CARD).is_some(), "C155 in the 4p set");
        assert!(set.definition("A016").is_some(), "A016 in the 4p set");

        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != CARD)
            .map(|c| c.id.clone())
            .collect();
        occupations.sort();
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "A016")
            .map(|c| c.id.clone())
            .collect();
        minors.sort();
        assert!(
            occupations.len() >= 28 && minors.len() >= 28,
            "enough cards for four deterministic hands"
        );

        let mut hands = vec![vec![]; 4];
        hands[0].push(CARD.to_owned());
        hands[1].push("A016".to_owned());
        let mut occ_iter = occupations.into_iter();
        let mut minor_iter = minors.into_iter();
        for hand in hands.iter_mut() {
            let occs = hand
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|c| c.kind == CardKind::Occupation)
                })
                .count();
            let mins = hand
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|c| c.kind == CardKind::MinorImprovement)
                })
                .count();
            hand.extend(occ_iter.by_ref().take(7 - occs));
            hand.extend(minor_iter.by_ref().take(7 - mins));
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 3500,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("C155 four-player game setup");
        // Pin the round-1 action space card so the live-engine test can occupy
        // a known Round 1-14 card with another player's worker; swap the drawn
        // stage-1 card back into the hidden deck to keep its 14-card invariant.
        let drawn = game.public.revealed[0];
        let pinned = crate::model::RoundCard::MajorImprovement;
        game.public.revealed = vec![pinned];
        if drawn != pinned {
            if let Some(pos) = game.hidden_round_deck.iter().position(|&c| c == pinned) {
                game.hidden_round_deck[pos] = drawn;
            }
        }
        game
    }

    /// Seat 0 plays C155 on the Lessons space in round 1.
    fn play_c155(game: &mut Game) {
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.active_player, 0);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("C155 plays for free on Lessons");
        assert!(
            game.public.players[0]
                .played_cards
                .contains(&CARD.to_string()),
            "C155 entered the owner's played area"
        );
    }

    // ---- C155-normal ------------------------------------------------------

    #[test]
    fn c155_play_immediately_grants_one_grain_in_live_engine() {
        let mut game = c155_game();
        let grain_before = game.public.players[0].supply.get(Good::Grain);
        let food_before = game.public.players[0].supply.get(Good::Food);
        play_c155(&mut game);
        assert_eq!(
            game.public.players[0].supply.get(Good::Grain),
            grain_before + 1,
            "C155-normal: immediate +1 grain on play"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before,
            "the returning-home food is not granted on play"
        );
        assert_eq!(
            game.public.players[0].card_play_rounds.get(CARD).copied(),
            Some(1),
            "the play round is recorded for the returning-home trigger"
        );
    }

    // ---- C155-counts-round-cards-any-player ------------------------------

    /// Scheduled C155 effects at `ReturningHomeStart` for `owner`.
    fn c155_scheduled(
        game: &Game,
        owner: usize,
    ) -> Vec<crate::returning_home::ScheduledHomeEffect> {
        scheduled_gains(game, ReturningHomeStage::ReturningHomeStart)
            .into_iter()
            .filter(|effect| effect.card_id == CARD && effect.owner == owner)
            .collect()
    }

    #[test]
    fn c155_counts_occupied_round_cards_of_any_player_and_excludes_base_spaces() {
        let mut game = c155_game();
        play_c155(&mut game);
        let food_before = game.public.players[0].supply.get(Good::Food);

        // Seat 1 occupies the only revealed Round 1-14 action space card
        // (MajorImprovement) by playing the free minor A016 there; nobody else
        // takes a round card. Several base spaces and Lessons are also used.
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "A016".to_owned(),
            },
        })
        .expect("seat 1 occupies the round 1 action space card");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 2 takes Forest");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .expect("seat 3 takes ClayPit");
        game.apply(Action {
            space: Space::ReedBank,
            detail: Detail::None,
        })
        .expect("seat 0 takes ReedBank");
        game.apply(Action {
            space: Space::Grove,
            detail: Detail::None,
        })
        .expect("seat 1 takes Grove");
        game.apply(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("seat 2 takes Fishing");
        let food_before_final = game.public.players[0].supply.get(Good::Food);
        let used_before_final = game.public.used.clone();
        game.apply(Action {
            space: Space::Copse,
            detail: Detail::None,
        })
        .expect("seat 3's final placement completes round 1");

        assert_eq!(game.public.round, 2, "round 1 finished");
        assert!(
            used_before_final.contains(&Space::Lessons)
                && used_before_final.contains(&Space::MajorImprovement),
            "Lessons and the round card were both occupied at returning-home start"
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before_final + 1,
            "one occupied Round 1-14 card (by another player) grants 1 food; base spaces and Lessons are excluded"
        );
        assert!(food_before_final >= food_before);
    }

    #[test]
    fn c155_counts_each_occupied_round_card_once_for_any_owner() {
        let mut game = c155_game();
        play_c155(&mut game);

        // Three occupied Round 1-14 cards: two with a single person (one of
        // them the owner's own, one another player's), one with two people on
        // the same card (counts once). Base spaces and Lessons are excluded.
        game.public.used.clear();
        game.public.used.insert(Space::MajorImprovement); // round 1 card, another player
        game.public.used.insert(Space::Fencing); // round 2 card, owner
        game.public.used.insert(Space::SheepMarket); // round 4 card, two people
        game.public.used.insert(Space::Forest); // base space
        game.public.used.insert(Space::Lessons); // lessons
        game.public.used.insert(Space::DayLaborer); // base space

        let effects = c155_scheduled(&game, 0);
        assert_eq!(effects.len(), 1, "exactly one C155 scheduled effect");
        assert_eq!(effects[0].stage, ReturningHomeStage::ReturningHomeStart);
        assert_eq!(effects[0].max_per_round, Some(1), "once-per-play cap");
        assert_eq!(
            effects[0].op,
            ReturningHomeOp::Gain {
                goods: BTreeMap::from([(Good::Food, 3)]),
                points: 0,
            },
            "3 food for 3 occupied action space cards regardless of owner or occupant count"
        );

        let food_before = game.public.players[0].supply.get(Good::Food);
        let transition = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::ReturningHomeStart,
            effects.clone(),
        )
        .expect("queue executes");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 3
        );
        // Duplicate-execution guard: the stage is completed, and resubmitting
        // the same effect list is blocked both by stage completion and by
        // `max_per_round: Some(1)`.
        let second = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::ReturningHomeStart,
            effects,
        )
        .expect("second queue call is a no-op");
        assert_eq!(second, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before + 3,
            "no duplicate food grant"
        );
    }

    #[test]
    fn c155_zero_occupied_round_cards_schedules_nothing() {
        let mut game = c155_game();
        play_c155(&mut game);
        game.public.used.clear();
        game.public.used.insert(Space::Forest);
        game.public.used.insert(Space::Lessons);
        assert!(
            c155_scheduled(&game, 0).is_empty(),
            "0 occupied Round 1-14 cards schedules no Gain op"
        );
    }

    // ---- C155-no-trigger-next-round --------------------------------------

    #[test]
    fn c155_does_not_trigger_in_a_later_round() {
        let mut game = c155_game();
        play_c155(&mut game);
        game.public.used.clear();
        game.public.used.insert(Space::MajorImprovement); // round 1 card
        game.public.used.insert(Space::Fencing); // round 2 card
        assert_eq!(
            c155_scheduled(&game, 0).len(),
            1,
            "round 1 is the play round"
        );

        game.public.round = 2;
        assert!(
            c155_scheduled(&game, 0).is_empty(),
            "C155-no-trigger-next-round: no returning-home food in round 2"
        );
        let food_before = game.public.players[0].supply.get(Good::Food);
        let transition = execute_returning_home_queue(
            &mut game,
            ReturningHomeStage::ReturningHomeStart,
            Vec::new(),
        )
        .expect("queue executes");
        assert_eq!(transition, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before,
            "no food granted in a later round"
        );
    }
}
