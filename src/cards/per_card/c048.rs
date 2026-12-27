// C048 農園 (Farmstead) - per-card definition (Issue #3717).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text row 385, the
// authoritative source for this card):
//   「未使用の農場スペースを使った各手番の後に食料1を得る。」
// After each turn in which you make at least one unused farmyard space
// used, you get 1 food.
//
// Cost: none. Prerequisite: 1 occupation played (ledger `職業1`, spec
// play.prerequisites `occupations_played_count` 1). 0 printed points,
// stays in the played area (spec post_play.destination `played_area`).
//
// Mechanism (the B027 工具箱 card-specific shape): the card-specific
// `CardEffect::AfterTurnUnusedFarmSpaceGain { good: Food, amount: 1 }`
// rides the after-worker dispatch (`EventKind::WorkerPlaced` with the
// engine's pre-action player snapshot). The grant fires once per owner
// turn whose snapshot diff shows the unused-farmyard-space count dropped
// (`crate::cards::unused_farm_spaces`: `Tile::Empty` with no stable).
// Placing a room or field tile, building a stable and fencing a cell into
// a pasture (`Tile::Pasture`) all use the space; goods merely sitting on a
// space do not. Several spaces used inside one action still grant the
// printed 1 food once for the turn (spec frequency `per_use` over the
// `unused_farm_space_used` turn trigger). Renovation without new rooms,
// plowing is a use (it decrements the count), family growth and
// improvement purchases do not — they leave the count unchanged. The
// grant is mandatory (printed 「得る」, spec optional false), so it resolves
// inline with no pending decision on both the paused and headless paths.
// Playing C048 itself never qualifies because the pre-action snapshot
// does not yet carry the card (the B027/D027 snapshot guard).
//
// Sources: ledger card_text row C048 (source_url
// https://agricola.cloudfree.jp/?p=3041, third-party BGA wiki, checked
// 2026-11-24 per data/bga-card-specs/C048.json; eligibility basis
// consul_dirigens_rule, official rules
// https://shop.asmodee.ca/img/product/description/EN-AGRICOLA-CONSUL_DIRIGENS-RULES.pdf)
// and the spec JSON data/bga-card-specs/C048.json (`bga_checked`, no
// unresolved fields; test contract C048-unused-farm-space-food). The
// printed English text was corroborated against the unofficial kendred
// card database (https://github.com/kendred/agricola-card-lookup/issues/43,
// unofficial, accessed 2026-12-26): "After each turn in which you make at
// least one unused farmyard space used, you get 1 food", prerequisite
// 1 occupation, no cost, no passing. No official ruling on the
// per-turn-vs-per-space reading was found; the spec's turn trigger plus
// the printed 「各手番の後」fix the once-per-turn reading, matching the
// B027 snapshot-diff precedent for the same printed shape.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for C048 農園 (Farmstead).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C048".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(1),
            },
            CardEffect::AfterTurnUnusedFarmSpaceGain {
                good: crate::model::Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, verified_band_c_cards, CardEffect,
        CardKind, CardRequirement, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundCard, Space, Tile};

    const CARD: &str = "C048";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C048.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C048.json"
    ));

    #[test]
    fn c048_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, Vec::<(Good, u32)>::new());
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::AfterTurnUnusedFarmSpaceGain {
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn c048_definition_matches_the_spec_and_contract() {
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C048 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "農園");
        assert_eq!(spec["identity"]["name_en"], "Farmstead");
        assert_eq!(spec["bga"]["listed"], "yes");
        assert_eq!(spec["bga"]["playable"], "yes");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{
                "predicate": "occupations_played_count",
                "params": { "count": 1 },
                "negate": false,
            }])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "unused_farm_space_used");
        assert_eq!(spec["effects"][0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(spec["effects"][0]["steps"][0]["target"], "owner");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["resource"], "food");
        assert_eq!(spec["effects"][0]["steps"][0]["params"]["amount"], 1);
        assert_eq!(spec["effects"][0]["optional"], false);
        assert_eq!(spec["effects"][0]["frequency"], "per_use");

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("C048 tests JSON");
        let ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("cases array")
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert!(ids.contains(&"C048-unused-farm-space-food"));
        assert!(ids.contains(&"C048-prereq-occupation"));
        assert!(ids.contains(&"C048-legal-play"));
    }

    #[test]
    fn c048_is_collected_into_the_game_card_set_through_band_c() {
        // build.rs collects src/cards/per_card/*.rs automatically; band C
        // chains the C-prefixed slice into the default registry, so the
        // registered game set must contain C048 at every player count,
        // exactly once.
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == CARD));
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("C048 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
        let in_band_c: Vec<_> = verified_band_c_cards()
            .into_iter()
            .filter(|card| card.id == CARD)
            .collect();
        assert_eq!(
            in_band_c.len(),
            1,
            "band C chains exactly one C048 (no duplicate literal in band_c.rs)"
        );
    }

    /// Contract `C048-prereq-occupation` / `C048-legal-play`
    /// (data/bga-card-tests/C048.json): the card is free but needs 1 played
    /// occupation. A dummy effect-free occupation in the set isolates the
    /// prerequisite (the b018 harness shape).
    #[test]
    fn c048_needs_one_played_occupation_and_no_cost() {
        let mut set = card_set_for_game(2, true);
        set.definitions.push(crate::cards::CardDefinition {
            use_limit: None,
            id: "OCC1".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        let def = set.definition(CARD).expect("C048 registered").clone();
        let mut player = Player::new(0, 3);
        assert!(
            !can_play(&set, &def, &player, 3, 0),
            "no occupation played yet: the printed 職業1 prerequisite gates the play"
        );
        player.played_cards.push("OCC1".into());
        assert!(
            can_play(&set, &def, &player, 3, 0),
            "one occupation played: the free card is playable"
        );
    }

    /// A 2-player full-catalog game where seat 0 has one (effect-free)
    /// occupation already in the played area and has played C048 at the
    /// Meeting Place; seat 1 took Day Laborer, so seat 0 acts again (the
    /// B027 fixture pattern).
    fn c048_game() -> Game {
        let cards = card_set_for_game(2, true);
        assert!(cards.definition(CARD).is_some());
        let mut occupations: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        occupations.dedup();
        let mut minors: Vec<String> = cards
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        minors.dedup();
        assert!(occupations.len() >= 14 && minors.len() >= 13);
        let mut seat0_hand = vec![CARD.to_string()];
        seat0_hand.extend(occupations.iter().take(7).cloned());
        seat0_hand.extend(minors.iter().take(6).cloned());
        let mut seat1_hand: Vec<String> = occupations.iter().skip(7).take(7).cloned().collect();
        seat1_hand.extend(minors.iter().skip(6).take(7).cloned());
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3717,
                additional_action_space_enabled: false,
            },
            cards,
            vec![seat0_hand, seat1_hand],
            0,
        )
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 must start");
        // Satisfy the 職業1 prerequisite: move one effect-free occupation
        // from wherever the deal left it into seat 0's played area, so the
        // printed prerequisite is met without playing it for real (its
        // empty effect list keeps the fixture's later turns free of
        // unrelated after-worker grants; the b018 hand-surgery shape).
        let dummy = game
            .card_set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation && card.effects.is_empty())
            .map(|card| card.id.clone())
            .min()
            .expect("the catalog holds an effect-free occupation");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != &dummy);
        }
        game.cards.undealt.retain(|id| id != &dummy);
        game.public.players[0].played_cards.push(dummy);
        game.public.players[0].supply.food = 0;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_string(),
            },
        })
        .expect("C048 must be playable at the Meeting Place");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            "C048 entered the played area"
        );
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "playing C048 itself grants nothing (the play turn uses no farmyard space)"
        );
        assert!(!game.has_pending(), "playing C048 raises no decision");
        assert_eq!(game.public.active_player, 1, "seat 1 moves next");
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 0, "seat 0 acts again");
        game
    }

    /// Reveal a round card in the current round without touching the rest
    /// of the deck (the B027 fixture idiom) so the fencing scenario can
    /// place a worker on the Fencing space in round 1.
    fn reveal(game: &mut Game, target: RoundCard) {
        if game.public.revealed.contains(&target) {
            return;
        }
        let index = game
            .hidden_round_deck
            .iter()
            .position(|&card| card == target)
            .expect("card is still hidden");
        let swap = game.public.revealed.len() - 1;
        let displaced = game.public.revealed[swap];
        game.public.revealed[swap] = target;
        game.hidden_round_deck[index] = displaced;
    }

    /// Contract `C048-unused-farm-space-food`
    /// (data/bga-card-tests/C048.json): building a stable on a previously
    /// unused farmyard space grants the printed 1 food after the turn.
    /// The grant is mandatory, so the headless one-shot path applies it
    /// inline with no decision.
    #[test]
    fn c048_stable_build_turn_grants_one_food() {
        let mut game = c048_game();
        let owner = &mut game.public.players[0];
        owner.supply.food = 0;
        owner.supply.wood = 2;
        owner.supply.clay = 2;

        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![1],
            },
        })
        .expect("stable build resolves headless");
        assert!(!game.has_pending(), "the mandatory grant never pauses");
        assert!(game.public.players[0].farm[1].stable, "the stable was built");
        assert_eq!(
            game.public.players[0].supply.food, 1,
            "using a previously unused farmyard space grants the printed 1 food"
        );
    }

    /// A fence build also uses the previously unused space (the cell
    /// becomes a fenced pasture), so the same 1 food is granted.
    #[test]
    fn c048_fence_build_turn_grants_one_food() {
        let mut game = c048_game();
        reveal(&mut game, RoundCard::Fencing);
        let owner = &mut game.public.players[0];
        owner.supply.food = 0;
        owner.supply.wood = 6;

        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence {
                pastures: vec![vec![4]],
            },
        })
        .expect("fence build resolves headless");
        assert!(!game.has_pending());
        assert!(
            matches!(game.public.players[0].farm[4].tile, Tile::Pasture { .. }),
            "the pasture was fenced"
        );
        assert_eq!(
            game.public.players[0].supply.food, 1,
            "fencing an unused space grants the printed 1 food"
        );
    }

    /// A work turn that touches no farmyard space (Forest) grants nothing.
    #[test]
    fn c048_turn_without_using_a_farm_space_grants_nothing() {
        let mut game = c048_game();
        game.public.players[0].supply.food = 0;

        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("Forest resolves headless");
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "no farmyard space became used, so no food is granted"
        );
    }

    /// The grant is for the OWNER's turns only: seat 1 using a farmyard
    /// space on their own farm does not feed seat 0.
    #[test]
    fn c048_opponent_turn_grants_the_owner_nothing() {
        let mut game = c048_game();
        // Seat 0 spends their second turn inertly so seat 1 acts again.
        game.public.players[0].supply.food = 0;
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        assert_eq!(game.public.active_player, 1, "seat 1 acts");
        let opponent = &mut game.public.players[1];
        opponent.supply.wood = 2;
        opponent.supply.clay = 2;

        game.apply(Action {
            space: Space::FarmExpansion,
            detail: Detail::Build {
                rooms: vec![],
                stables: vec![1],
            },
        })
        .expect("opponent stable build resolves headless");
        assert!(
            game.public.players[1].farm[1].stable,
            "the opponent built their stable"
        );
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "the opponent's farmyard use never grants the C048 owner food"
        );
    }
}
