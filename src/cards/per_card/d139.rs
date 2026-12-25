// D139 議長 (Chairman) - per-card definition (Issue #3300).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (paraphrased from the ledger row in
// data/bga-card-base-ledger.csv and data/bga-card-specs/D139.json):
// each time the Meeting Place action space is used, before that action
// resolves, the Chairman owner gains 1 food and the player using the space
// gains 1 food. When the owner is the player using the space, the owner
// gains 1 food once (the two gains are the same person, not two gains).
//
// Cost: none (spec play.cost []), no prerequisite, 0 printed points.
// Eligibility: 3 and 4 players only (spec bga.eligibility 2=no / 3=yes /
// 4=yes), so the card is dealt only into 3-/4-player games.
//
// Mechanism: `CardEffect::OtherPlayerInterruptCard { kind: D139Chairman }`.
// The live wiring is the shared pre-placement income point, not the
// after-worker interrupt scan: `crate::engine::placement_income` previews
// the acting player's 1-food gain (so the gained food can pay the Meeting
// Place minor-improvement cost), and
// `crate::card_events::grant_placement_income` commits that gain plus the
// non-acting owner's gain before `execute_work` charges any cost. The gain
// is mandatory, so no pending decision is opened. This card-specific
// placement-income wiring is what resolves the spec's recorded
// before-other-player-worker-space vocabulary gap.
//
// Sources: ledger row D139 (card_text), spec data/bga-card-specs/D139.json
// (references a third-party BGA wiki card page and the unofficial
// Agricola Revised Edition Compendium v4.1, both checked when the spec was
// authored), and the same BGA wiki card page rechecked 2026-12-25. The
// printed timing and gainers are unambiguous in those sources, so no
// ruling had to be guessed. Test contract: data/bga-card-tests/D139.json
// (D139-other-player-meeting / D139-owner-meeting / D139-other-action).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

/// Returns the CardDefinition for D139 議長 (Chairman).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D139".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OtherPlayerInterruptCard {
            kind: OtherPlayerInterruptCardKind::D139Chairman,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space};
    use crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind;

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D139.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D139.json"
    ));

    #[test]
    fn d139_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "D139");
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "the occupation has no cost");
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OtherPlayerInterruptCard {
                kind: OtherPlayerInterruptCardKind::D139Chairman,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D139 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "議長");
        assert_eq!(spec["identity"]["name_en"], "Chairman");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        for players in ["2", "3", "4"] {
            let expected = if players == "2" { "no" } else { "yes" };
            assert_eq!(
                spec["bga"]["eligibility"][players], expected,
                "ledger eligible_{players} must match the spec"
            );
        }
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_other_player_action");
        assert_eq!(
            effect["conditions"][0]["predicate"], "action_space_name",
            "the trigger watches an action-space use"
        );
        assert_eq!(
            effect["conditions"][0]["params"]["space"], "meeting_place",
            "the trigger space is the Meeting Place"
        );
        let owner_step = &effect["steps"][0];
        assert_eq!(owner_step["operation"], "gain_resource");
        assert_eq!(owner_step["target"], "owner");
        assert_eq!(owner_step["params"]["good"], "food");
        assert_eq!(owner_step["params"]["amount"], 1);
        let actor_step = &effect["steps"][1];
        assert_eq!(actor_step["operation"], "gain_resource");
        assert_eq!(actor_step["target"], "other");
        assert_eq!(actor_step["params"]["good"], "food");
        assert_eq!(actor_step["params"]["amount"], 1);
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D139 contract");
        let cases: Vec<&serde_json::Value> =
            tests["cases"].as_array().expect("cases").iter().collect();
        assert_eq!(
            cases.len(),
            3,
            "D139-other-player-meeting / D139-owner-meeting / D139-other-action"
        );
        assert_eq!(cases[0]["id"], "D139-other-player-meeting");
        assert_eq!(cases[1]["id"], "D139-owner-meeting");
        assert_eq!(cases[2]["id"], "D139-other-action");
    }

    #[test]
    fn d139_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D139")
                .count(),
            1
        );
    }

    #[test]
    fn d139_is_registered_and_dealt_at_three_and_four_players_only() {
        let registry = crate::registry::build_default_registry().expect("default registry builds");
        assert!(
            registry.get_by_external("D139").is_some(),
            "D139 is in the default registry"
        );
        assert!(
            card_set_for_game(3, true).definition("D139").is_some(),
            "D139 is dealt at 3 players"
        );
        assert!(
            card_set_for_game(4, true).definition("D139").is_some(),
            "D139 is dealt at 4 players"
        );
        assert!(
            card_set_for_game(2, true).definition("D139").is_none(),
            "D139 is 3-/4-player only and must not be dealt at 2 players"
        );
    }

    #[test]
    fn d139_plays_for_no_cost_into_the_played_area() {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut player = Player::new(0, 1);
        let mut hand = vec!["D139".to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            "D139",
            CardKind::Occupation,
            1,
            0,
        )
        .expect("the free occupation is playable");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec!["D139"]);
    }

    // --- Engine-level Meeting Place flow ----------------------------------
    //
    // A035 (cost: exactly 1 food; prerequisite: two played occupations;
    // no on-play choice) is the before-timing probe: the acting player
    // starts at 0 food, so playing A035 through Meeting Place can only
    // succeed when the Chairman gain lands before the action's cost is
    // charged. The two prerequisite occupations are seeded as already
    // played in the probe test below.

    fn d139_engine_game() -> (Game, CardSet) {
        let set = card_set_for_game(3, true);
        assert!(
            set.definition("D139").is_some(),
            "D139 must be wired into the 3-player deal pool"
        );
        let a035 = set
            .definition("A035")
            .expect("A035 must be in the 3-player set")
            .clone();
        assert_eq!(a035.kind, CardKind::MinorImprovement);
        assert_eq!(
            a035.cost,
            vec![(Good::Food, 1)],
            "A035 is the exactly-1-food minor used as the before-timing probe"
        );

        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.retain(|id| id != "D139");
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement)
            .map(|card| card.id.clone())
            .collect();
        minors.retain(|id| id != "A035");
        assert!(
            occupations.len() >= 20 && minors.len() >= 20,
            "enough cards to deal seven occupations and minors to three seats"
        );

        let mut hands: Vec<Vec<String>> = Vec::new();
        // Seat 0 holds D139 plus six filler occupations.
        let mut seat0 = vec!["D139".to_owned()];
        seat0.extend(occupations[0..6].iter().cloned());
        // Seat 1 holds the food-cost probe minor, A035.
        let mut seat1_minors = vec!["A035".to_owned()];
        seat1_minors.extend(minors[0..6].iter().cloned());
        seat0.extend(minors[6..13].iter().cloned());
        let mut seat1 = occupations[6..13].to_vec();
        seat1.extend(seat1_minors);
        let mut seat2 = occupations[13..20].to_vec();
        seat2.extend(minors[13..20].iter().cloned());
        hands.push(seat0);
        hands.push(seat1);
        hands.push(seat2);

        let game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 3300,
                additional_action_space_enabled: false,
            },
            set.clone(),
            hands,
            0,
        )
        .expect("D139 engine game setup");
        (game, set)
    }

    fn play_d139(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D139".to_owned(),
            },
        })
        .expect("playing D139 succeeds");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D139"));
        assert_eq!(game.public.active_player, 1, "the turn passes to seat 1");
    }

    fn set_foods(game: &mut Game, foods: [u32; 3]) {
        for (seat, food) in foods.iter().enumerate() {
            game.public.players[seat].supply.set(Good::Food, *food);
        }
    }

    fn foods(game: &Game) -> [u32; 3] {
        [
            game.public.players[0].supply.get(Good::Food),
            game.public.players[1].supply.get(Good::Food),
            game.public.players[2].supply.get(Good::Food),
        ]
    }

    /// Contract case D139-other-player-meeting, extended with the
    /// before-timing probe: seat 1 has 0 food and pays exactly 1 food for
    /// A035 through Meeting Place, which works only when the Chairman gain
    /// is granted before the action resolves. The third seat gains nothing.
    #[test]
    fn d139_engine_other_player_meeting_place_gains_food_before_the_action() {
        let (mut game, _set) = d139_engine_game();
        play_d139(&mut game);
        // A035 requires two played occupations; seat 1 holds A035 but has
        // played none, so move two of seat 1's dealt occupations from hand
        // to played to keep the probe focused on the Chairman food timing.
        // (Moving, not copying: the card-partition check requires every
        // card to live in exactly one zone.)
        let probe_occupations: Vec<String> = {
            let hand = &mut game.cards.hands[1];
            let mut moved = Vec::new();
            let mut i = 0;
            while moved.len() < 2 && i < hand.len() {
                let is_occupation = _set
                    .definition(&hand[i])
                    .is_some_and(|c| c.kind == CardKind::Occupation);
                if is_occupation {
                    moved.push(hand.remove(i));
                } else {
                    i += 1;
                }
            }
            moved
        };
        assert_eq!(
            probe_occupations.len(),
            2,
            "seat 1 holds at least two occupations to satisfy the A035 prerequisite"
        );
        game.public.players[1]
            .played_cards
            .extend(probe_occupations);
        set_foods(&mut game, [0, 0, 3]);

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A035".to_owned(),
            },
        })
        .expect("seat 1 plays A035 with the food gained from D139");

        assert!(game.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == "A035"));
        assert_eq!(
            foods(&game),
            [1, 0, 3],
            "owner gains 1 before the action; the actor gains 1 then pays 1 \
             for A035; the uninvolved third seat gains nothing"
        );
        assert!(!game.has_pending(), "the mandatory gain opens no decision");
    }

    /// Contract case D139-owner-meeting: the owner using Meeting Place
    /// gains exactly 1 food, not one per clause.
    #[test]
    fn d139_engine_owner_meeting_place_gains_exactly_one_food() {
        let (mut game, _set) = d139_engine_game();
        play_d139(&mut game);
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 1 uses Forest");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 2 uses Day Laborer");
        assert_eq!(game.public.active_player, 0, "the turn returns to seat 0");
        set_foods(&mut game, [0, 2, 2]);

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::None,
        })
        .expect("the owner uses Meeting Place");

        assert_eq!(
            foods(&game),
            [1, 2, 2],
            "the owner-user gains exactly 1 food; nobody else gains"
        );
        assert!(!game.has_pending(), "the mandatory gain opens no decision");
    }

    /// Contract case D139-other-action: a non-Meeting-Place space (here
    /// Forest, which never pays food) by another player triggers nothing.
    #[test]
    fn d139_engine_other_space_does_not_trigger_chairman() {
        let (mut game, _set) = d139_engine_game();
        play_d139(&mut game);
        set_foods(&mut game, [0, 0, 0]);

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 1 uses Forest");

        assert_eq!(
            foods(&game),
            [0, 0, 0],
            "no food is gained when the used space is not Meeting Place"
        );
        assert!(!game.has_pending());
    }
}
