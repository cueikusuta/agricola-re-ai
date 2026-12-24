// D048 市民のはりぼて (Civic Facade) - per-card definition (Issue #3088,
// wave 1a; reissue of #3070).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row D048 `card_text`, the
// authoritative source for this card):
//   「各ラウンドの開始前に、手札の進歩よりも職業のほうが多ければ、食料1を得る。」
// Minor improvement, cost 1 clay (ledger `cost` column `clay:1`), 0 printed
// points, prerequisite 「3部屋」 (ledger `prerequisite` column): playable
// only with at least 3 rooms of any house material.
//
// The prerequisite rides the dedicated `CardRequirement::MinimumRooms`
// variant (the at-least mirror of `ExactRoomCount`; no prior variant
// carried the reading), judged at play time in both the boardless play
// validator (`cards::play_cost`) and the dispatcher's Replace-phase
// `handle_prerequisite`.
//
// The body rides the dedicated
// `CardEffect::StartRoundGainIfHandOccupationsExceedMinors` variant: at
// each round start the dispatcher (`card_events::round`) counts the
// owner's unplayed occupations vs unplayed minor improvements in their
// own hand through the card-kind lookup and grants 1 food only when
// occupations strictly exceed minors. The counting mirrors the
// card-dedicated op `d_round_and_cooking_ops::apply_civic_effigy_round_start`
// (which pins the printed 1-food form and is covered by
// tests/d_round_and_cooking_ops.rs); the handler keeps the sibling
// round-start variants' generic good/amount gain. The hand-less legacy
// on-play projection cannot judge the comparison and no-ops explicitly
// (see the arm in `cards::apply_on_play_with_receipts`).
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains,
// so D048 reaches the default registry for 2-4 players (the spec's
// eligibility) with a live round-start dispatch path.
// Spec: data/bga-card-specs/D048.json; contract cases:
// data/bga-card-tests/D048.json (`D048-cost-prereq`).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D048 市民のはりぼて (Civic Facade).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D048".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Clay, 1)],
        points: 0,
        effects: vec![
            // 「3部屋」: at least 3 rooms at play time.
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumRooms(3),
            },
            // Each round start: hand occupations > hand minors -> 1 food.
            CardEffect::StartRoundGainIfHandOccupationsExceedMinors {
                good: Good::Food,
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
        all_per_card_definitions, can_play, card_set_for_game, play, verified_basic_card_set,
        CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    };
    use crate::d_round_and_cooking_ops::apply_civic_effigy_round_start;
    use crate::model::{Config, Game, Good, Player, Supply, Tile};

    const CARD: &str = "D048";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D048.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D048.json"
    ));

    fn set_with_d048() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Set connected room tiles on `player` for `rooms` in 2..=5.
    /// `Player::new` already places rooms on cells 0 and 5 (vertically
    /// adjacent); adding cells 1, 6, 2 in sequence keeps the room
    /// component orthogonally connected for `Game::validate`.
    fn set_room_count(player: &mut Player, rooms: usize) {
        match rooms {
            2 => {}
            3 => {
                player.farm[1].tile = Tile::Room;
            }
            4 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
            }
            5 => {
                player.farm[1].tile = Tile::Room;
                player.farm[6].tile = Tile::Room;
                player.farm[2].tile = Tile::Room;
            }
            other => panic!("unsupported test room count {other}"),
        }
        assert_eq!(player.rooms(), rooms);
    }

    #[test]
    fn d048_definition_matches_the_ledger_row_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, "D048");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        // Ledger cost column: clay:1.
        assert_eq!(definition.cost, vec![(Good::Clay, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumRooms(3),
                },
                CardEffect::StartRoundGainIfHandOccupationsExceedMinors {
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D048 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "市民のはりぼて");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "clay", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effects = spec["effects"].as_array().expect("spec carries effects");
        assert_eq!(effects.len(), 1);
        assert_eq!(effects[0]["trigger"], "round_start");
        assert_eq!(effects[0]["steps"][0]["operation"], "gain_resource");
        assert_eq!(
            effects[0]["steps"][0]["params"],
            serde_json::json!({ "good": "food", "amount": 1 })
        );

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D048 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(cases, vec!["D048-cost-prereq"]);
    }

    #[test]
    fn d048_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == "D048")
                .count(),
            1
        );
    }

    #[test]
    fn d048_is_in_the_game_card_set_at_every_player_count() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains;
        // the spec makes D048 eligible at 2/3/4 players and its round-start
        // effect is wired, so it joins the dealt pool at every count.
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D048 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Clay, 1)]);
            assert_eq!(card.points, 0);
            assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        }
    }

    /// Contract `D048-cost-prereq`: the printed 1-clay cost and the
    /// 「3部屋」 prerequisite (at least 3 rooms, not exactly 3).
    #[test]
    fn d048_contract_cost_and_three_room_prerequisite() {
        let set = set_with_d048();
        let def = set.definition(CARD).expect("D048 definition");

        // 2 rooms + clay: prerequisite missing.
        let mut player = Player::new(0, 1);
        set_room_count(&mut player, 2);
        player.supply.clay = 1;
        assert!(
            !can_play(&set, def, &player, 5, 0),
            "two rooms do not meet the 3-room prerequisite"
        );

        // 3 rooms + clay: playable.
        set_room_count(&mut player, 3);
        assert!(
            can_play(&set, def, &player, 5, 0),
            "three rooms and 1 clay allow the play"
        );

        // 4 rooms + clay: still playable (at-least, not exact).
        set_room_count(&mut player, 4);
        assert!(
            can_play(&set, def, &player, 5, 0),
            "four rooms still meet an at-least-3 prerequisite"
        );

        // 3 rooms, no clay: printed cost missing.
        let mut broke = Player::new(0, 1);
        set_room_count(&mut broke, 3);
        assert!(
            !can_play(&set, def, &broke, 5, 0),
            "no clay cannot pay the printed cost"
        );
    }

    #[test]
    fn d048_plays_for_its_printed_cost_into_the_played_area() {
        let set = set_with_d048();
        let mut player = Player::new(0, 1);
        set_room_count(&mut player, 3);
        player.supply.clay = 1;
        let mut hand = vec!["D048".to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            "D048",
            CardKind::MinorImprovement,
            5,
            0,
        )
        .expect("the printed cost and prerequisite are met");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec!["D048"]);
        assert_eq!(player.supply.clay, 0, "1 clay paid");
    }

    #[test]
    fn d048_refuses_to_play_below_three_rooms() {
        let set = set_with_d048();
        let mut player = Player::new(0, 1);
        player.supply.clay = 1;
        let old = player.clone();
        let mut hand = vec!["D048".to_owned()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut player,
                "D048",
                CardKind::MinorImprovement,
                5,
                0,
            )
            .is_err(),
            "the starting 2-room house cannot play D048"
        );
        assert_eq!(hand, vec!["D048".to_owned()], "the card stays in hand");
        assert_eq!(player, old, "nothing changes on a refused play");
    }

    #[test]
    fn d048_helper_op_grants_food_only_on_strict_majority() {
        // The card-dedicated op pins the printed 1-food form the handler's
        // count comparison mirrors.
        let mut supply = Supply::default();
        assert_eq!(apply_civic_effigy_round_start(&mut supply, 3, 3), 0);
        assert_eq!(apply_civic_effigy_round_start(&mut supply, 2, 4), 0);
        assert_eq!(supply.get(Good::Food), 0);
        assert_eq!(apply_civic_effigy_round_start(&mut supply, 4, 3), 1);
        assert_eq!(supply.get(Good::Food), 1);
    }

    /// Two-player game where seat 0 owns played D048. Returns the game
    /// plus four sampled occupation ids and four sampled minor ids from
    /// the real pool, parked in the undealt zone for hand fixtures.
    fn game_with_d048() -> (Game, Vec<String>, Vec<String>) {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .take(4)
            .map(|card| card.id.clone())
            .collect();
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
            .take(4)
            .map(|card| card.id.clone())
            .collect();
        assert_eq!(occupations.len(), 4);
        assert_eq!(minors.len(), 4);

        let config = Config {
            players: 2,
            seed: 48,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        // Pin the start player to seat 0 (B069 fixture pattern) and keep
        // any delayed well food out of the food-delta assertions.
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.delayed_well.clear();
        game.public.well_food_schedule.clear();
        game.public.players[0].played_cards.push(CARD.to_owned());
        game.public.players[0].card_points += card_definition().points;
        game.public.players[0].supply.food = 0;
        (game, occupations, minors)
    }

    /// Deal the given hands, first retaining every sampled id out of
    /// all zones (the B069 fixture pattern) so no sampled card is dealt
    /// twice.
    fn deal_hands(game: &mut Game, seat0: Vec<String>, seat1: Vec<String>) {
        let sampled: Vec<String> = seat0.iter().chain(&seat1).cloned().collect();
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| !sampled.contains(id));
        }
        game.cards.undealt.retain(|id| !sampled.contains(id));
        game.cards.hands[0] = seat0;
        game.cards.hands[1] = seat1;
    }

    #[test]
    fn d048_grants_food_at_round_start_only_when_hand_occupations_exceed_minors() {
        let (mut game, occ, minors) = game_with_d048();

        // Round 2 start: owner's hand 2 occupations > 1 minor -> +1 food.
        // The other player's occupation-heavy hand must not matter here;
        // the symmetric case below pins the owner-hand reading.
        deal_hands(
            &mut game,
            vec![occ[0].clone(), occ[1].clone(), minors[0].clone()],
            vec![minors[1].clone()],
        );
        game.start_round().expect("round 2 start must succeed");
        assert_eq!(game.public.round, 2);
        assert_eq!(
            game.public.players[0].supply.food, 1,
            "hand occupations exceeding minors grants 1 food at round start"
        );

        // Round 3 start: owner's hand 1 occupation < 2 minors -> no gain,
        // even though the other player's hand is occupation-heavy.
        deal_hands(
            &mut game,
            vec![occ[0].clone(), minors[0].clone(), minors[1].clone()],
            vec![occ[1].clone(), occ[2].clone()],
        );
        game.public.players[0].supply.food = 0;
        game.start_round().expect("round 3 start must succeed");
        assert_eq!(game.public.round, 3);
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "fewer hand occupations than minors grants nothing"
        );

        // Round 4 start: equal counts (2 = 2) -> no gain (strictly more).
        deal_hands(
            &mut game,
            vec![
                occ[0].clone(),
                occ[1].clone(),
                minors[0].clone(),
                minors[1].clone(),
            ],
            vec![],
        );
        game.public.players[0].supply.food = 0;
        game.start_round().expect("round 4 start must succeed");
        assert_eq!(game.public.round, 4);
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "equal hand counts grant nothing"
        );
    }

    #[test]
    fn d048_grants_nothing_while_unplayed() {
        let (mut game, occ, minors) = game_with_d048();
        // Remove D048 from the played area: an unplayed card in hand-majority
        // territory must not fire (the effect lives in the played area).
        game.public.players[0].played_cards.retain(|id| id != CARD);
        deal_hands(
            &mut game,
            vec![occ[0].clone(), occ[1].clone(), minors[0].clone()],
            vec![],
        );
        game.start_round().expect("round 2 start must succeed");
        assert_eq!(
            game.public.players[0].supply.food, 0,
            "D048 only fires from the played area"
        );
    }
}
