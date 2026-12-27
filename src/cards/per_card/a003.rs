// A003 ペーパーナイフ (Paper Knife) - per-card definition (Issue #2801, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for A003 ペーパーナイフ (Paper Knife).
///
/// Choose three occupations (all if fewer), then optionally play the random
/// draw without tuition. Only the knife passes left. The shared effect tag
/// routes A003 to its own continuation. See data/bga-card-specs/A003.json.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A003".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost: 0 }],
        post_play: PostPlayDestination::LeftNeighborHand,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, CardDefinition, CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Space};

    const CARD: &str = "A003";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A003.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A003.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a003_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, "A003");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Wood, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::LeftNeighborHand);
        match definition.effects.as_slice() {
            [CardEffect::OnPlayDrawPlayOrPassOccupation { food_cost }] => {
                assert_eq!(
                    *food_cost, 0,
                    "the optional occupation play waives its occupation fee"
                );
            }
            other => panic!("unexpected A003 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A003 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "wood", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "on_play");
        assert_eq!(effect["frequency"], "once_per_play");
        assert_eq!(effect["decision_owner"], "owner");
        let step = &effect["steps"][0]["params"];
        assert_eq!(step["kind"], "owner_choose_subset_then_draw_one");
        assert_eq!(step["pool"], "occupation");
        assert_eq!(step["choose_count"], 3);
        assert_eq!(step["when_fewer"], "use_all");
        assert_eq!(step["draw_count"], 1);
        assert_eq!(step["then"], "may_play_without_occupation_fee");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A003 contract");
        let contract: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        for required in ["A003-normal", "A003-few-cards", "A003-decline"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a003_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A003 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A003 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Wood, 1)]);
            assert_eq!(card.post_play, PostPlayDestination::LeftNeighborHand);
        }
    }

    // ---------------- real-engine behaviour ----------------

    /// A scenario occupation whose own printed payout (1 grain) and points (2)
    /// show up when the knife plays it free.
    fn occ(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 2,
            effects: vec![CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1,
            }],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    fn plain_minor(id: &str) -> CardDefinition {
        CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        }
    }

    /// Seven occupations and seven minor improvements per seat, with the knife
    /// in `a003_seat`'s hand replacing one minor (`CardState::from_hands`
    /// demands the exact 7+7 counts).
    fn engine_hands(players: usize, a003_seat: usize) -> Vec<Vec<String>> {
        let mut hands = vec![Vec::new(); players];
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                hand.push(format!("A003_SCEN_OCC_{:02}", seat * 7 + offset));
            }
        }
        for (seat, hand) in hands.iter_mut().enumerate() {
            for offset in 0..7 {
                if seat == a003_seat && offset == 0 {
                    hand.push(CARD.to_owned());
                } else {
                    hand.push(format!("A003_SCEN_MIN_{:02}", seat * 7 + offset));
                }
            }
        }
        hands
    }

    fn definition_for(id: &str) -> CardDefinition {
        if id == CARD {
            card_definition()
        } else if id.starts_with("A003_SCEN_OCC") {
            occ(id)
        } else {
            plain_minor(id)
        }
    }

    fn engine_game(players: usize, a003_seat: usize) -> Game {
        let hands = engine_hands(players, a003_seat);
        let mut definitions = Vec::new();
        for hand in &hands {
            for id in hand {
                definitions.push(definition_for(id));
            }
        }
        let set = CardSet { definitions };
        set.validate(players)
            .expect("the A003 scenario set must validate");
        Game::with_cards_and_hands_with_start_player(
            Config {
                players,
                seed: 3,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .expect("the A003 scenario game must be constructible")
    }

    fn play_minor_action() -> Action {
        Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        }
    }

    /// Play the knife from `seat`'s hand through `Space::MeetingPlace`.
    fn play_a003(game: &mut Game, seat: usize) {
        assert_eq!(game.public.active_player, seat);
        game.apply(play_minor_action())
            .expect("A003 must be playable here");
        assert!(
            !game.has_pending(),
            "the headless API answers both Paper Knife choices"
        );
    }

    fn take(game: &mut Game, seat: usize, space: Space) {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("the placement must be legal");
    }

    // Contract A003-normal: a full hand still yields exactly one free
    // occupation play (occupations_sampled 3 / occupation_played 1 /
    // occupation_cost_paid 0), the other candidates stay in hand, the knife's
    // own 1 wood is paid, and the knife travels to the left neighbour.
    #[test]
    fn a003_plays_the_drawn_occupation_free_and_passes_itself_left() {
        let mut game = engine_game(2, 0);
        game.start_round().expect("round 1 must start");
        game.public.players[0].supply.set(Good::Wood, 1);
        let wood_before = game.public.players[0].supply.wood;
        let grain_before = game.public.players[0].supply.grain;
        let hand_len_before = game.cards.hands[0].len();

        play_a003(&mut game, 0);

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.wood,
            wood_before - 1,
            "the knife's own 1 wood is paid"
        );
        // Headless picks its first three legal candidates, then uses the
        // same reproducible draw as a player interacting through Web.
        assert_eq!(owner.played_cards.len(), 1);
        assert!(["A003_SCEN_OCC_00", "A003_SCEN_OCC_01", "A003_SCEN_OCC_02"]
            .contains(&owner.played_cards[0].as_str()));
        assert_eq!(owner.supply.grain, grain_before + 1);
        assert_eq!(owner.card_points, 2);
        // The knife never stays in front of the owner; the unchosen candidates
        // (including the other sampled ones) stay in the owner's hand.
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(game.cards.hands[1].iter().any(|id| id == CARD));
        for candidate in ["A003_SCEN_OCC_00", "A003_SCEN_OCC_01", "A003_SCEN_OCC_02"] {
            assert_ne!(
                game.cards.hands[0].iter().any(|id| id == candidate),
                owner.played_cards[0] == candidate
            );
        }
        assert_eq!(game.cards.hands[0].len(), hand_len_before - 2);
        game.validate().expect("state stays valid after the play");
    }

    // The knife costs 1 wood: without it the play itself is refused and
    // nothing moves.
    #[test]
    fn a003_requires_paying_its_own_wood_cost() {
        let mut game = engine_game(2, 0);
        game.start_round().expect("round 1 must start");
        game.public.players[0].supply.set(Good::Wood, 0);
        let hand_before = game.cards.hands[0].clone();

        assert!(
            game.apply(play_minor_action()).is_err(),
            "without 1 wood the knife cannot be played"
        );
        assert!(game.public.players[0].played_cards.is_empty());
        assert_eq!(game.cards.hands[0], hand_before);
    }

    // B003 密造酒 passes itself left from the last seat, wrapping to seat 0;
    // the knife shares the same post-play destination.
    #[test]
    fn a003_passes_left_from_the_last_seat_wrapping_to_seat_zero() {
        let mut game = engine_game(4, 3);
        game.start_round().expect("round 1 must start");
        game.public.players[3].supply.set(Good::Wood, 1);
        let wood_before = game.public.players[3].supply.wood;

        take(&mut game, 0, Space::Forest);
        take(&mut game, 1, Space::ReedBank);
        take(&mut game, 2, Space::DayLaborer);
        play_a003(&mut game, 3);

        // Seat 3's default nomination is the first three of its group;
        // its chosen card is sampled within that group.
        let owner = &game.public.players[3];
        assert_eq!(owner.supply.wood, wood_before - 1);
        assert_eq!(owner.played_cards.len(), 1);
        assert!(["A003_SCEN_OCC_21", "A003_SCEN_OCC_22", "A003_SCEN_OCC_23"]
            .contains(&owner.played_cards[0].as_str()));
        assert!(!game.cards.hands[3].iter().any(|id| id == CARD));
        assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        game.validate()
            .expect("state stays valid after the wrapped play");
    }

    // A003-few-cards uses the same worker continuation as a full hand.
    #[test]
    fn a003_short_hands_play_only_an_available_occupation_and_pass_the_knife() {
        for count in 0..=2 {
            let mut game = engine_game(2, 0);
            game.start_round().expect("round 1 must start");
            game.public.players[0].supply.set(Good::Wood, 1);
            game.public.players[0].supply.set(Good::Food, 0);
            // engine_hands deals seven occupations before the minors.
            let discarded = game.cards.hands[0].drain(count..7).collect();
            game.cards.discarded.insert(0, discarded);
            game.public.players[0].has_discarded_from_hand = true;
            let mut expected = game.cards.hands[0].clone();
            expected.retain(|id| id != CARD);
            let grain = game.public.players[0].supply.grain;

            play_a003(&mut game, 0);

            let owner = &game.public.players[0];
            assert_eq!(owner.supply.wood, 0);
            assert_eq!(owner.supply.food, 0);
            assert!(game.cards.hands[1].iter().any(|id| id == CARD));
            if count == 0 {
                assert!(owner.played_cards.is_empty());
                assert_eq!(owner.supply.grain, grain);
            } else {
                assert_eq!(owner.played_cards.len(), 1);
                let drawn = &owner.played_cards[0];
                assert!(drawn.starts_with("A003_SCEN_OCC_") && expected.contains(drawn));
                expected.retain(|id| id != drawn);
                assert_eq!(owner.supply.grain, grain + 1);
                assert_eq!(owner.card_points, 2);
            }
            expected.sort();
            let mut remaining = game.cards.hands[0].clone();
            remaining.sort();
            assert_eq!(remaining, expected);
            game.validate().expect("valid short-hand play");
        }
    }
}
