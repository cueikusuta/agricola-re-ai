// D024 兄弟愛 (Brotherly Love) - per-card definition (Issue #3084, wave 1b
// shared mechanism 3: consecutive / simultaneous placement).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Minor improvement, cost 1 food, 0 printed points, no prerequisite
// (ledger cost / prerequisite columns and data/bga-card-specs/D024.json,
// cross-checked against the BGA wiki card page and the Revised Edition
// compendium references recorded in the spec). Stays in the played area.
//
// The body is wired in the engine by played-card id, the same pattern B024
// (投げ縄) uses for its consecutive pair: `effects` stays empty and the
// grant / declaration / pair progress lives in `src/engine/work.rs` on the
// per-player `Player::special_ops.simultaneous_placement_stage` slot. While the
// owner has exactly 4 family members, their 3rd-person turn offers the
// simultaneous placement of the 3rd and 4th persons: declaring it keeps
// the turn with the owner for the 4th placement (no other player is
// interleaved, which is how this engine expresses the simultaneous pair),
// and the 4th person may re-enter the space the 3rd person was just placed
// on. Declaring is optional; placing the 3rd person without declaring
// consumes the offer and the ordinary one-placement-per-turn and
// sole-occupancy premises apply again. Playing the card itself is one
// ordinary turn and never creates the offer.

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D024 兄弟愛 (Brotherly Love).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D024".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_basic_card_set,
        CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, AnytimePayload, Detail, FreeAction};
    use crate::model::{Config, Game, Good, Player, Space};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D024.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D024.json"
    ));

    fn declare_action() -> FreeAction {
        FreeAction::CardAnytime {
            card_id: "D024".to_owned(),
            effect_index: 0,
            payload: AnytimePayload::Simple,
        }
    }

    fn work(game: &mut Game, space: Space) {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("worker placement applies");
    }

    /// 2-player game where both seats have 4 family members and seat 0
    /// holds D024 in the played area. The round is opened with the mutated
    /// family counts so the work quotas are [4, 4].
    fn d024_game(seed: u64) -> Game {
        let mut set = verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            },
            set,
        )
        .expect("D024 scenario game setup");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D024");
        }
        game.cards.undealt.retain(|id| id != "D024");
        game.public.players[0].family = 4;
        game.public.players[1].family = 4;
        game.public.players[0].played_cards.push("D024".to_owned());
        game.public.start_player = 0;
        game.start_round().expect("round 1 start");
        assert_eq!(game.public.work_quota, vec![4, 4]);
        assert_eq!(game.public.active_player, 0);
        game
    }

    /// Advance both seats through their first two persons so seat 0's
    /// 3rd-person turn starts with the simultaneous offer pending.
    fn reach_third_person_turn(game: &mut Game) {
        work(game, Space::Forest);
        work(game, Space::ClayPit);
        work(game, Space::GrainSeeds);
        work(game, Space::ReedBank);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![2, 2]);
    }

    fn stage(game: &Game, player: usize) -> u8 {
        game.public.players[player]
            .special_ops
            .simultaneous_placement_stage
    }

    #[test]
    fn d024_definition_matches_the_spec() {
        let card = card_definition();
        assert_eq!(card.id, "D024");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            card.effects.is_empty(),
            "the simultaneous pair is wired in the engine, like B024"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D024 spec is valid JSON");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([]),
            "the exact-4 condition and simultaneous placement are resolved"
        );
        assert_eq!(spec["play"]["printed_points"], 0);
    }

    #[test]
    fn d024_contract_cases_are_recorded() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D024 contract is valid JSON");
        let ids: Vec<_> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(ids, vec!["D024-four-people", "D024-not-four-people"]);
    }

    /// Collected exactly once by build.rs. Like A036/D009, D024 stays out
    /// of the default registry deal pools for now: registering it would
    /// reshuffle the seeded deals pinned by the protected integration
    /// fixtures. The engine wiring is live whenever a game's card set
    /// carries the definition (the scenario tests below push it in).
    #[test]
    fn d024_is_collected_once_but_stays_out_of_default_deal_pools() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D024")
                .count(),
            1
        );
        for players in 2..=4usize {
            assert!(
                card_set_for_game(players, true)
                    .definition("D024")
                    .is_none(),
                "{players}-player default pool keeps its seeded composition"
            );
        }
    }

    /// Contract D024-four-people / D024-not-four-people (play side): the
    /// card is playable for its printed food cost regardless of family
    /// size; only the simultaneous-placement effect is gated on exactly 4.
    #[test]
    fn d024_play_needs_only_its_printed_food_cost() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let card = card_definition();
        let mut player = Player::new(0, 3);
        player.supply.food = 1;
        assert!(can_play(&set, &card, &player, 1, 0));

        player.supply.food = 0;
        assert!(!can_play(&set, &card, &player, 1, 0));
        let before = player.clone();
        let mut hand = vec!["D024".to_owned()];
        assert!(play(
            &set,
            &mut hand,
            &mut player,
            "D024",
            CardKind::MinorImprovement,
            1,
            0
        )
        .is_err());
        assert_eq!(hand, vec!["D024".to_owned()], "the card stays in hand");
        assert_eq!(player, before, "a refused play changes nothing");
    }

    /// Representative verification (Issue #3084): declaring the offer at
    /// the 3rd-person turn places the 3rd and 4th persons back to back with
    /// no opponent turn in between, and the 4th person may re-enter the
    /// 3rd person's space.
    #[test]
    fn d024_simultaneous_pair_places_third_and_fourth_on_the_same_space() {
        let mut game = d024_game(3084);
        reach_third_person_turn(&mut game);

        let declare = declare_action();
        assert!(
            game.legal_anytime_actions(0).contains(&declare),
            "the simultaneous offer is declarable at the 3rd-person turn"
        );
        assert!(!game.legal_anytime_actions(1).contains(&declare));
        game.apply_free(0, declare).expect("declare D024 pair");
        assert!(game.d024_declared(0));

        let food_before = game.public.players[0].supply.food;
        work(&mut game, Space::DayLaborer);
        let food_after_first = game.public.players[0].supply.food;
        assert_eq!(game.public.workers_placed[0], 3, "3rd person placed");
        assert_eq!(
            game.public.active_player, 0,
            "no opponent turn is interleaved between the pair"
        );
        assert_eq!(game.public.workers_placed[1], 2);
        assert_eq!(
            game.d024_second_placement_space(0),
            Some(Space::DayLaborer),
            "the 3rd person's space re-opens for the 4th person"
        );
        assert!(game.available_spaces().contains(&Space::DayLaborer));
        assert!(game.legal_spaces().contains(&Space::DayLaborer));

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.workers_placed[0], 4, "4th person placed");
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(2),
            "both persons occupy the shared space"
        );
        assert_eq!(
            game.public.players[0].supply.food,
            food_after_first + (food_after_first - food_before),
            "each person uses the space"
        );
        assert_eq!(
            game.public.active_player, 1,
            "the turn passes after the pair"
        );
        assert_eq!(stage(&game, 0), 0, "the pair stage is closed");
        game.validate().expect("valid state after the pair");
    }

    /// The pair does not have to share a space: the 4th person may equally
    /// go to any other available space.
    #[test]
    fn d024_simultaneous_pair_may_use_two_different_spaces() {
        let mut game = d024_game(3085);
        reach_third_person_turn(&mut game);
        game.apply_free(0, declare_action())
            .expect("declare D024 pair");

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.active_player, 0);
        work(&mut game, Space::MeetingPlace);
        assert_eq!(game.public.workers_placed[0], 4);
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(1)
        );
        assert_eq!(
            game.public
                .space_occupants
                .get(&Space::MeetingPlace)
                .copied(),
            Some(1)
        );
        assert_eq!(game.public.active_player, 1);
        game.validate().expect("valid state after the pair");
    }

    /// Placing the 3rd person without declaring consumes the offer: the
    /// ordinary rotation resumes and the 4th person cannot re-enter the
    /// occupied space.
    #[test]
    fn d024_undeclared_third_placement_consumes_offer_and_blocks_same_space() {
        let mut game = d024_game(3086);
        reach_third_person_turn(&mut game);
        assert!(stage(&game, 0) != 0, "offer is pending before placement");

        work(&mut game, Space::DayLaborer);
        assert_eq!(game.public.workers_placed[0], 3);
        assert_eq!(
            game.public.active_player, 1,
            "an undeclared pair keeps the ordinary rotation"
        );
        assert_eq!(stage(&game, 0), 0, "the offer is consumed");

        // Seat 1 takes its 3rd turn, then seat 0's same-space re-entry is
        // rejected and leaves the state untouched.
        work(&mut game, Space::MeetingPlace);
        assert_eq!(game.public.active_player, 0);
        let before = game.clone();
        assert!(
            game.apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .is_err(),
            "sole occupancy applies again without a declared pair"
        );
        assert_eq!(game.public.workers_placed, before.public.workers_placed);
        assert_eq!(
            game.public.space_occupants.get(&Space::DayLaborer).copied(),
            Some(1)
        );
    }

    /// The offer is gated on exactly 4 family members with 2 workers
    /// remaining, mirroring the printed condition: 3 or 5 family members
    /// and a missing card all stay inactive.
    #[test]
    fn d024_offer_requires_exactly_four_family_and_two_remaining() {
        fn offer_game(family: u8, quota: u8, with_card: bool) -> Game {
            let mut set = verified_basic_card_set(2).expect("verified 2-player set");
            set.definitions.push(card_definition());
            let mut game = Game::with_cards(
                Config {
                    players: 2,
                    seed: 3087,
                    additional_action_space_enabled: false,
                },
                set,
            )
            .expect("offer scenario setup");
            game.public.players[0].family = family;
            game.public.work_quota[0] = quota;
            game.public.workers_placed[0] = 2;
            game.public.active_player = 0;
            if with_card {
                game.public.players[0].played_cards.push("D024".to_owned());
            }
            game.grant_d024_simultaneous_offer(0);
            game
        }

        let four = offer_game(4, 4, true);
        assert!(
            four.can_declare_d024(0),
            "exactly 4 with 2 remaining offers"
        );
        assert!(four.legal_anytime_actions(0).contains(&declare_action()));

        let three = offer_game(3, 3, true);
        assert_eq!(stage(&three, 0), 0, "3 family members: no offer");
        assert!(!three.can_declare_d024(0));

        let five = offer_game(5, 5, true);
        assert_eq!(stage(&five, 0), 0, "5 family members: no offer");
        assert!(!five.can_declare_d024(0));

        let cardless = offer_game(4, 4, false);
        assert_eq!(stage(&cardless, 0), 0, "without the card: no offer");
        assert!(!cardless.can_declare_d024(0));
    }
}
