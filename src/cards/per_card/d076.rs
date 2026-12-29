// D076 生活保護 (Social Benefits) - per-card definition (Issue #3118).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Authoritative source: data/bga-card-base-ledger.csv row 581 (`D076`):
// minor improvement, cost 1 reed, 0 printed points, prerequisite at most 1
// occupation, eligible at 2/3/4 players. Stays in the owner's played area
// (`docs/rule-decisions.md` Issue #715 and `docs/dband-spec-check.md` line 75):
// immediately after each harvest's feeding phase (before breeding), if the
// owner has no food (`supply.food == 0`), gain 1 wood and 1 clay. A harvest
// skipped by C108 居候 has no feeding phase for its owner and never fires.
//
// `build.rs` auto-collects every non-`mod` file in `src/cards/per_card/` into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains so the
// default registry and `card_set_for_game` register D076 without editing any
// `band` file or the ledger CSV.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the `CardDefinition` for D076 生活保護 (Social Benefits).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D076".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Reed, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(1),
            },
            CardEffect::HarvestFeedingEndGainIfNoFood {
                gains: vec![(Good::Wood, 1), (Good::Clay, 1)],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_effect_meta::{meta as effect_meta, TriggerPhase};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, play, verified_basic_card_set,
        CardEffect, CardKind, CardSet, PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::harvest::{apply_post_feeding_reliefs, FeedingPlan, SimpleHarvestDetails};
    use crate::model::{pasture_border, Animal, Config, Game, Good, Pasture, Player, Space, Tile};
    use std::collections::BTreeSet;

    const ID: &str = "D076";
    const LEDGER: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-base-ledger.csv"
    ));
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D076.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D076.json"
    ));

    fn d076_set() -> CardSet {
        CardSet {
            definitions: vec![
                card_definition(),
                crate::cards::CardDefinition {
                    use_limit: None,
                    id: "X1".to_owned(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 1,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                },
                crate::cards::CardDefinition {
                    use_limit: None,
                    id: "X2".to_owned(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 1,
                    effects: vec![],
                    post_play: PostPlayDestination::PlayedArea,
                },
            ],
        }
    }

    /// Place D076 directly into `seat`'s played area while preserving card-zone
    /// uniqueness and card-point invariants.
    fn put_d076_in_play(game: &mut Game, seat: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != ID);
        }
        game.cards.undealt.retain(|c| c != ID);
        if !game.public.players[seat]
            .played_cards
            .iter()
            .any(|c| c == ID)
        {
            game.public.players[seat].played_cards.push(ID.to_owned());
            game.public.players[seat].card_points += card_definition().points;
        }
    }

    /// Place an occupation directly into `seat`'s played area while preserving
    /// card-zone uniqueness and `card_points`.
    fn put_occupation_in_play(game: &mut Game, seat: usize, card_id: &str) {
        let points = game
            .card_set
            .definition(card_id)
            .map_or(0, |card| card.points);
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != card_id);
        }
        game.cards.undealt.retain(|c| c != card_id);
        if !game.public.players[seat]
            .played_cards
            .iter()
            .any(|c| c == card_id)
        {
            game.public.players[seat]
                .played_cards
                .push(card_id.to_owned());
            game.public.players[seat].card_points += points;
        }
    }

    /// Build a 2-player default-pool game where seat 0 holds D076 plus a full
    /// 7-occupation / 7-minor hand and starts first.
    fn game_with_d076_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "D076 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3118,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("2-player game with D076 in hand")
    }

    fn occupation_ids(set: &CardSet) -> Vec<String> {
        set.definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect()
    }

    // ---------------- definition / ledger / spec / registration ----------------

    #[test]
    fn d076_definition_matches_the_printed_card_and_ledger() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Reed, 1)]);
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: crate::cards::CardRequirement::MaximumOccupations(1),
                },
                CardEffect::HarvestFeedingEndGainIfNoFood {
                    gains: vec![(Good::Wood, 1), (Good::Clay, 1)],
                },
            ]
        );

        let gain_effect = &definition.effects[1];
        assert_eq!(
            gain_effect.public_tag(),
            "harvest_feeding_end_gain_if_no_food"
        );
        let gain_meta = effect_meta(gain_effect);
        assert_eq!(gain_meta.phase, TriggerPhase::After);
        assert_eq!(gain_meta.tag, "harvest_feeding_end_gain_if_no_food");

        // Cross-check the authoritative ledger row 581 (`D076`).
        let ledger_row = LEDGER
            .lines()
            .find(|line| line.starts_with("D076,"))
            .expect("D076 row must exist in data/bga-card-base-ledger.csv");
        let cols: Vec<&str> = ledger_row.split(',').collect();
        assert_eq!(cols[0], "D076");
        assert_eq!(cols[1], "D");
        assert_eq!(cols[2], "minor_improvement");
        assert_eq!(cols[3], "生活保護");
        assert_eq!(cols[6], "reed:1");
        assert_eq!(cols[7], "none");
        assert_eq!(cols[8], "職業最大1");
        assert_eq!(cols[9], "0");
        assert_eq!(cols[20], "yes");
        assert_eq!(cols[21], "yes");
        assert_eq!(cols[22], "yes");

        // Cross-check the spec and contract metadata (note: the contract's
        // stale `passes_to_left_neighbor` flag was superseded by Issue #715
        // in docs/rule-decisions.md, so we assert the played_area ruling).
        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D076 spec JSON");
        assert_eq!(spec["card_id"], ID);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "reed", "amount": 1 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "occupation_count", "params": { "max": 1 } }])
        );
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "harvest_feeding_end");
        assert_eq!(spec["effects"][0]["conditions"], serde_json::json!([]));
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(CONTRACT).expect("D076 contract JSON");
        let contract_ids: Vec<&str> = tests["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(contract_ids, spec_ids);
        assert_eq!(
            contract_ids,
            vec![
                "D076-no-food-gain-wood-clay",
                "D076-has-food-no-gain",
                "D076-multiple-harvests",
            ]
        );
    }

    #[test]
    fn d076_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let registered = registry
            .get_by_external(ID)
            .expect("D076 must stay catalogued in the default registry");
        assert_eq!(registered.to_card_definition(), card_definition());

        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let Some(card) = set.definition(ID) else {
                panic!("D076 must be dealt at {players} players");
            };
            assert_eq!(*card, card_definition());
        }

        // The built-in A/B 2-player preset deliberately excludes D-deck cards.
        let basic = verified_basic_card_set(2).expect("2-player basic preset");
        assert!(
            basic.definition(ID).is_none(),
            "D076 must not enter the A/B 2-player preset"
        );
    }

    // ---------------- play cost & prerequisite checks ----------------

    #[test]
    fn d076_play_cost_and_maximum_one_occupation_prerequisite() {
        let set = d076_set();
        let d076 = set.definition(ID).expect("D076 definition");

        // 0 occupations + 1 reed -> legal, pays 1 reed, grants no wood/clay on play.
        let mut p0 = Player::new(0, 0);
        p0.supply.reed = 1;
        let mut hand = vec![ID.to_owned()];
        assert!(can_play(&set, d076, &p0, 1, 0));
        play(
            &set,
            &mut hand,
            &mut p0,
            ID,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("0 occs ok");
        assert_eq!(p0.supply.reed, 0);
        assert_eq!(p0.supply.wood, 0, "no on-play wood");
        assert_eq!(p0.supply.clay, 0, "no on-play clay");
        assert_eq!(p0.supply.food, 0, "no on-play food");
        assert_eq!(p0.played_cards, vec![ID.to_owned()]);
        assert!(hand.is_empty());

        // Prerequisite is play-time only: playing occupations after D076 stays legal.
        let mut occ_hand = vec!["X1".to_owned(), "X2".to_owned()];
        play(&set, &mut occ_hand, &mut p0, "X1", CardKind::Occupation, 2, 0)
            .expect("1st occ after D076");
        play(&set, &mut occ_hand, &mut p0, "X2", CardKind::Occupation, 3, 0)
            .expect("2nd occ after D076 must remain legal");
        assert!(p0.played_cards.iter().any(|c| c == "X2"));

        // 1 occupation + 1 reed -> legal, pays 1 reed.
        let mut p1 = Player::new(0, 0);
        p1.supply.reed = 2;
        p1.played_cards.push("X1".to_owned());
        let mut hand1 = vec![ID.to_owned()];
        assert!(can_play(&set, d076, &p1, 4, 0));
        play(
            &set,
            &mut hand1,
            &mut p1,
            ID,
            CardKind::MinorImprovement,
            4,
            0,
        )
        .expect("1 occ ok");
        assert_eq!(p1.supply.reed, 1);
        assert_eq!(p1.played_cards, vec!["X1".to_owned(), ID.to_owned()]);

        // 2 occupations + 1 reed -> rejected by MaximumOccupations(1).
        let mut p2 = Player::new(0, 0);
        p2.supply.reed = 1;
        p2.played_cards = vec!["X1".to_owned(), "X2".to_owned()];
        let before = p2.clone();
        let mut hand2 = vec![ID.to_owned()];
        assert!(!can_play(&set, d076, &p2, 1, 0));
        assert!(play(
            &set,
            &mut hand2,
            &mut p2,
            ID,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        assert_eq!(p2, before, "failed play leaves player unchanged");
        assert_eq!(hand2, vec![ID.to_owned()], "failed play keeps card in hand");

        // 0 reed + 0 occupations -> rejected by reed cost.
        let mut p_no_reed = Player::new(0, 0);
        let before_no_reed = p_no_reed.clone();
        let mut hand_no_reed = vec![ID.to_owned()];
        assert!(!can_play(&set, d076, &p_no_reed, 1, 0));
        assert!(play(
            &set,
            &mut hand_no_reed,
            &mut p_no_reed,
            ID,
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        assert_eq!(p_no_reed, before_no_reed);
        assert_eq!(hand_no_reed, vec![ID.to_owned()]);
    }

    #[test]
    fn d076_live_engine_play_enforces_reed_cost_and_max_occupations() {
        // Case 1: 1 reed + 0 occupations -> succeeds at MeetingPlace.
        let mut game = game_with_d076_in_hand();
        game.public.players[0].supply.reed = 1;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("0 occupations and 1 reed must allow playing D076");
        assert_eq!(game.public.players[0].supply.reed, 0);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert!(game.public.players[0].played_cards.iter().any(|c| c == ID));
        assert!(!game.cards.hands[0].iter().any(|c| c == ID));

        // Case 2: 1 reed + 1 occupation -> succeeds at MeetingPlace.
        let mut game1 = game_with_d076_in_hand();
        let occs = occupation_ids(&game1.card_set);
        game1.public.players[0].supply.reed = 1;
        put_occupation_in_play(&mut game1, 0, &occs[0]);
        assert_eq!(
            crate::card_animal_hold::occupation_count(
                &game1.public.players[0],
                &game1.card_set.definitions,
            ),
            1
        );
        game1
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: ID.to_owned(),
                },
            })
            .expect("1 occupation and 1 reed must allow playing D076");
        assert_eq!(game1.public.players[0].supply.reed, 0);
        assert!(game1.public.players[0].played_cards.iter().any(|c| c == ID));

        // Case 3: 1 reed + 2 occupations -> rejected before paying or moving card.
        let mut game2 = game_with_d076_in_hand();
        let occs2 = occupation_ids(&game2.card_set);
        game2.public.players[0].supply.reed = 1;
        for occ in &occs2[..2] {
            put_occupation_in_play(&mut game2, 0, occ);
        }
        assert_eq!(
            crate::card_animal_hold::occupation_count(
                &game2.public.players[0],
                &game2.card_set.definitions,
            ),
            2
        );
        let before2 = game2.public.players[0].clone();
        assert!(game2
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: ID.to_owned(),
                },
            })
            .is_err());
        assert_eq!(game2.public.players[0], before2);
        assert!(game2.cards.hands[0].iter().any(|c| c == ID));

        // Case 4: 0 reed + 0 occupations -> rejected by live cost gate.
        let mut game_no_reed = game_with_d076_in_hand();
        let before_no_reed = game_no_reed.public.players[0].clone();
        assert!(game_no_reed
            .apply(Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: ID.to_owned(),
                },
            })
            .is_err());
        assert_eq!(game_no_reed.public.players[0], before_no_reed);
        assert!(game_no_reed.cards.hands[0].iter().any(|c| c == ID));
    }

    // ---------------- post-feeding relief & harvest timing ----------------

    #[test]
    fn d076_post_feeding_relief_fires_only_when_owner_has_zero_food() {
        let defs = vec![card_definition()];

        // Seat 0: owner with 0 food -> gains 1 wood and 1 clay (food stays 0).
        // Seat 1: owner with 1 food -> gains nothing.
        // Seat 2: non-owner with 0 food -> gains nothing.
        let mut owner_empty = Player::new(0, 0);
        owner_empty.played_cards.push(ID.to_owned());
        owner_empty.supply.food = 0;
        owner_empty.supply.wood = 2;
        owner_empty.supply.clay = 1;
        let mut single = [owner_empty.clone()];
        assert!(apply_post_feeding_reliefs(&mut single, &defs).is_ok());

        let mut players = [
            owner_empty,
            {
                let mut p = Player::new(1, 0);
                p.played_cards.push(ID.to_owned());
                p.supply.food = 1;
                p.supply.wood = 2;
                p.supply.clay = 1;
                p
            },
            {
                let mut p = Player::new(2, 0);
                p.supply.food = 0;
                p.supply.wood = 2;
                p.supply.clay = 1;
                p
            },
        ];
        apply_post_feeding_reliefs(&mut players, &defs).unwrap();
        assert_eq!(players[0].supply.food, 0);
        assert_eq!(players[0].supply.wood, 3, "owner with 0 food gains 1 wood");
        assert_eq!(players[0].supply.clay, 2, "owner with 0 food gains 1 clay");
        assert_eq!(players[1].supply.food, 1);
        assert_eq!(players[1].supply.wood, 2, "owner with 1 food gains nothing");
        assert_eq!(players[1].supply.clay, 1, "owner with 1 food gains nothing");
        assert_eq!(players[2].supply.food, 0);
        assert_eq!(
            players[2].supply.wood, 2,
            "non-owner with 0 food gains nothing"
        );
        assert_eq!(
            players[2].supply.clay, 1,
            "non-owner with 0 food gains nothing"
        );
    }

    #[test]
    fn d076_harvest_relief_fires_after_exact_food_payment_not_before() {
        let mut game = game_with_d076_in_hand();
        put_d076_in_play(&mut game, 0);
        game.public.round = 4;
        // 2 adults owe 4 food in round 4.
        game.public.players[0].supply.food = 4;
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 0;
        game.public.players[1].supply.food = 4;

        let plans = vec![FeedingPlan::default(); 2];
        let breeding: Vec<_> = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();

        // Direct harvest path: starts with 4 food -> pays 4 -> ends feeding at 0 ->
        // gains wood+1 and clay+1.
        let mut preview = game.clone();
        preview.feed_after_fields(&plans).unwrap();
        assert_eq!(preview.public.players[0].supply.food, 0);
        assert_eq!(preview.public.players[0].begging, 0);
        assert_eq!(preview.public.players[0].supply.wood, 1);
        assert_eq!(preview.public.players[0].supply.clay, 1);

        game.harvest(&plans, &breeding).unwrap();
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].begging, 0);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 1);

        // Starts with 5 food -> pays 4 -> ends feeding at 1 -> does NOT fire.
        let mut surplus = game.clone();
        surplus.public.players[0].supply.food = 5;
        surplus.public.players[0].supply.wood = 0;
        surplus.public.players[0].supply.clay = 0;
        surplus.harvest(&plans, &breeding).unwrap();
        assert_eq!(surplus.public.players[0].supply.food, 1);
        assert_eq!(surplus.public.players[0].supply.wood, 0);
        assert_eq!(surplus.public.players[0].supply.clay, 0);

        // Starts with 3 food -> pays 3 and takes 1 begging marker -> ends feeding at 0 -> fires.
        let mut shortfall = game.clone();
        shortfall.public.players[0].supply.food = 3;
        shortfall.public.players[0].supply.wood = 0;
        shortfall.public.players[0].supply.clay = 0;
        shortfall.harvest(&plans, &breeding).unwrap();
        assert_eq!(shortfall.public.players[0].supply.food, 0);
        assert_eq!(shortfall.public.players[0].begging, 1);
        assert_eq!(shortfall.public.players[0].supply.wood, 1);
        assert_eq!(shortfall.public.players[0].supply.clay, 1);
    }

    #[test]
    fn d076_relief_fires_before_breeding_in_harvest() {
        let mut game = game_with_d076_in_hand();
        put_d076_in_play(&mut game, 0);
        // Advance through real round boundaries: a direct `public.round`
        // write is rejected with "round/revealed count mismatch" by
        // `Game::validate`, `start_round` is not (B069 pattern).
        while game.public.round < 4 {
            game.start_round().expect("round start must succeed");
        }
        game.public.players[0].supply.food = 4;
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 0;
        // Two sheep in a 2-cell pasture so breeding produces a 3rd sheep.
        let cells = vec![2, 3];
        game.public.players[0].pastures.push(Pasture {
            id: 0,
            cells: cells.clone(),
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        game.public.players[0].farm[2].tile = Tile::Pasture { id: 0 };
        game.public.players[0].farm[3].tile = Tile::Pasture { id: 0 };
        game.public.players[0].fences = pasture_border(&cells);
        game.public.players[1].supply.food = 4;
        game.validate()
            .expect("pre-harvest pasture fixture must validate");

        let plans = vec![FeedingPlan::default(); 2];
        let breeding: Vec<_> = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        assert_eq!(breeding[0].births.len(), 1, "sheep pair must breed");

        // Happy path: D076 relief AND breeding birth both resolve.
        let mut both = game.clone();
        both.harvest(&plans, &breeding).unwrap();
        assert_eq!(both.public.players[0].supply.wood, 1);
        assert_eq!(both.public.players[0].supply.clay, 1);
        assert_eq!(both.public.players[0].animal_count(Animal::Sheep), 3);

        // Ordering proof: even when the breeding plan fails after feeding,
        // D076 has already executed before breeding (`plan.apply`).
        let mut bad_breeding = breeding;
        bad_breeding[0].births[0].destination = crate::breeding::BirthDestination::Pasture(99);
        let mut before_birth_err = game.clone();
        assert!(before_birth_err.harvest(&plans, &bad_breeding).is_err());
        assert_eq!(
            before_birth_err.public.players[0].supply.wood, 1,
            "D076 must fire before breeding executes"
        );
        assert_eq!(
            before_birth_err.public.players[0].supply.clay, 1,
            "D076 must fire before breeding executes"
        );
    }

    #[test]
    fn d076_c108_skipped_harvest_does_not_fire_and_recovers_next_harvest() {
        let mut game = game_with_d076_in_hand();
        put_d076_in_play(&mut game, 0);
        game.public.round = 4;
        game.public.players[0].supply.food = 0;
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 0;
        game.public.players[1].supply.food = 4;
        game.public.players[0].c108_next_harvest_skip.arm();

        let plans = vec![FeedingPlan::default(); 2];
        let breeding: Vec<_> = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();
        game.harvest(&plans, &breeding).unwrap();
        assert_eq!(
            game.public.players[0].supply.wood, 0,
            "skipped harvest has no feeding phase, so D076 must not fire"
        );
        assert_eq!(game.public.players[0].supply.clay, 0);
        assert!(!game.public.players[0].c108_next_harvest_skip.armed);

        // Subsequent harvest without C108 skip fires D076 normally.
        game.public.round = 7;
        game.harvest(&plans, &breeding).unwrap();
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 1);
    }

    #[test]
    fn d076_overflow_fails_atomically_without_partial_gain() {
        let defs = vec![card_definition()];
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(ID.to_owned());
        owner.supply.food = 0;
        owner.supply.wood = u32::MAX;
        owner.supply.clay = 5;
        let before = owner.clone();
        let mut single = [owner.clone()];
        let err = apply_post_feeding_reliefs(&mut single, &defs).unwrap_err();
        assert_eq!(err.as_str(), "card resource overflow");
        let mut players = [owner];
        assert!(apply_post_feeding_reliefs(&mut players, &defs).is_err());
        assert_eq!(players[0], before, "no partial clay gain on wood overflow");
    }

    #[test]
    fn d076_fires_once_per_harvest_across_multiple_harvest_rounds() {
        let mut game = game_with_d076_in_hand();
        put_d076_in_play(&mut game, 0);
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 0;

        let plans = vec![FeedingPlan::default(); 2];
        let breeding: Vec<_> = game
            .public
            .players
            .iter()
            .map(crate::breeding::BreedingPlan::simple)
            .collect();

        for (expected, round) in (1_u32..).zip([4_u8, 7, 9]) {
            game.public.round = round;
            game.public.players[0].supply.food = 4;
            game.public.players[1].supply.food = 4;
            game.harvest(&plans, &breeding).unwrap();
            assert_eq!(game.public.players[0].supply.wood, expected);
            assert_eq!(game.public.players[0].supply.clay, expected);
            assert_eq!(game.public.players[0].supply.food, 0);
            assert_eq!(game.public.players[0].begging, 0);
        }
    }

    #[test]
    fn d076_grants_only_owner_in_three_and_four_player_games() {
        for player_count in [3_usize, 4] {
            let set = card_set_for_game(player_count, true);
            assert!(set.definition(ID).is_some());
            let mut game = Game::with_cards(
                Config {
                    players: player_count,
                    seed: 3118,
                    ..Config::default()
                },
                set,
            )
            .unwrap();
            let owner_seat = player_count - 1;
            put_d076_in_play(&mut game, owner_seat);
            game.public.round = 4;
            for player in &mut game.public.players {
                player.supply.food = 0;
                player.supply.wood = 0;
                player.supply.clay = 0;
                player.begging = 0;
            }
            let plans = vec![FeedingPlan::default(); player_count];
            let breeding: Vec<_> = game
                .public
                .players
                .iter()
                .map(crate::breeding::BreedingPlan::simple)
                .collect();
            game.harvest(&plans, &breeding).unwrap();
            for (seat, player) in game.public.players.iter().enumerate() {
                assert_eq!(
                    player.supply.food, 0,
                    "{player_count}p seat {seat} finished feeding at 0 food"
                );
                if seat == owner_seat {
                    assert_eq!(player.supply.wood, 1, "{player_count}p owner gains 1 wood");
                    assert_eq!(player.supply.clay, 1, "{player_count}p owner gains 1 clay");
                } else {
                    assert_eq!(
                        player.supply.wood, 0,
                        "{player_count}p non-owner with 0 food gains no wood"
                    );
                    assert_eq!(
                        player.supply.clay, 0,
                        "{player_count}p non-owner with 0 food gains no clay"
                    );
                }
            }
        }
    }

    // ---------------- live engine full-game harvest, save & replay ----------------

    fn first_plow_cell(game: &Game) -> usize {
        game.detail_hints(Space::Farmland)
            .plow_cells
            .first()
            .copied()
            .unwrap_or(1)
    }

    fn drive_seat_zero_action(game: &Game, legal: &[Space]) -> Action {
        let p0 = &game.public.players[0];
        let d076_played = p0.played_cards.iter().any(|c| c == ID);
        if !d076_played {
            if p0.supply.reed == 0 && legal.contains(&Space::ReedBank) {
                return Action {
                    space: Space::ReedBank,
                    detail: Detail::None,
                };
            }
            for space in [Space::MeetingPlace, Space::MajorImprovement] {
                if legal.contains(&space) {
                    return Action {
                        space,
                        detail: Detail::PlayMinor {
                            card_id: ID.to_owned(),
                        },
                    };
                }
            }
            if legal.contains(&Space::Farmland) {
                return Action {
                    space: Space::Farmland,
                    detail: Detail::Plow {
                        cell: first_plow_cell(game),
                    },
                };
            }
            for space in [Space::GrainSeeds, Space::VegetableSeeds] {
                if legal.contains(&space) {
                    return Action {
                        space,
                        detail: Detail::None,
                    };
                }
            }
        }
        if p0.supply.food < 4 && legal.contains(&Space::DayLaborer) {
            return Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            };
        }
        if legal.contains(&Space::MeetingPlace) {
            return Action {
                space: Space::MeetingPlace,
                detail: Detail::None,
            };
        }
        if legal.contains(&Space::Farmland) {
            return Action {
                space: Space::Farmland,
                detail: Detail::Plow {
                    cell: first_plow_cell(game),
                },
            };
        }
        for space in [Space::GrainSeeds, Space::VegetableSeeds] {
            if legal.contains(&space) {
                return Action {
                    space,
                    detail: Detail::None,
                };
            }
        }
        let round = game.public.round;
        panic!("expected a zero-food/wood/clay space to remain legal for seat 0 in round {round}");
    }

    fn drive_seat_one_action(game: &Game, legal: &[Space]) -> Action {
        let p1 = &game.public.players[1];
        if p1.supply.food < 4 && legal.contains(&Space::Fishing) {
            return Action {
                space: Space::Fishing,
                detail: Detail::None,
            };
        }
        for space in [Space::Forest, Space::ClayPit, Space::Fishing] {
            if legal.contains(&space) {
                return Action {
                    space,
                    detail: Detail::None,
                };
            }
        }
        for space in [Space::GrainSeeds, Space::VegetableSeeds, Space::DayLaborer] {
            if legal.contains(&space) {
                return Action {
                    space,
                    detail: Detail::None,
                };
            }
        }
        let round = game.public.round;
        panic!("expected a legal space for seat 1 in round {round}");
    }

    #[test]
    fn d076_live_game_round_four_harvest_save_and_replay_without_double_grant() {
        let config = Config {
            players: 2,
            seed: 3118,
            additional_action_space_enabled: false,
        };
        let set = card_set_for_game(2, true);
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();

        for _ in 0..40 {
            if game.public.round >= 5 {
                break;
            }
            let legal = game.legal_spaces();
            assert!(
                !legal.is_empty(),
                "legal placement must exist before round 5"
            );
            let action = if game.public.active_player == 0 {
                drive_seat_zero_action(&game, &legal)
            } else {
                drive_seat_one_action(&game, &legal)
            };
            game.apply(action).expect("scripted placement must succeed");
            assert!(!game.has_pending(), "no pending decision expected");
        }

        assert_eq!(game.public.round, 5, "round-4 harvest must have completed");
        let p0 = &game.public.players[0];
        assert!(p0.played_cards.iter().any(|c| c == ID));
        assert_eq!(
            p0.supply.food, 0,
            "exact 4 food paid during round-4 feeding"
        );
        assert_eq!(p0.begging, 0);
        assert_eq!(p0.supply.wood, 1, "D076 granted exactly 1 wood in round 4");
        assert_eq!(p0.supply.clay, 1, "D076 granted exactly 1 clay in round 4");
        game.validate().expect("post-harvest state must validate");

        // Save / load round-trip preserves D076, granted goods, and exact hashes.
        let saved = game.save_json().expect("save_json");
        let loaded = Game::load_json(&saved).expect("load_json");
        assert_eq!(loaded.state_hash(), game.state_hash());
        assert_eq!(loaded.integrity_hash(), game.integrity_hash());
        assert_eq!(loaded.public.players[0].supply.wood, 1);
        assert_eq!(loaded.public.players[0].supply.clay, 1);

        // Replay of the recorded log reaches the exact same state with no double grant.
        let events = game.log.events.clone();
        let replayed =
            Game::replay_with_setup_and_start_player(config, set, Some(hands), Some(0), &events)
                .expect("recorded game must replay");
        assert_eq!(replayed.state_hash(), game.state_hash());
        assert_eq!(replayed.public.players[0].supply.wood, 1);
        assert_eq!(replayed.public.players[0].supply.clay, 1);
    }

    #[test]
    fn d076_game_apply_harvest_triggers_relief_and_preview_leaves_state_clean() {
        let config = Config {
            players: 2,
            seed: 76,
            additional_action_space_enabled: false,
        };
        let set = card_set_for_game(2, true);
        let mut game = Game::with_cards(config, set).unwrap();
        while game.public.round < 4 {
            game.start_round().unwrap();
        }
        put_d076_in_play(&mut game, 0);
        game.public.players[0].supply.food = 4;
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 0;
        game.public.players[1].supply.food = 4;
        game.public.used = BTreeSet::from([Space::Farmland]);
        game.public.workers_placed = game.public.work_quota.clone();
        game.public.workers_placed[0] -= 1;
        game.public.active_player = 0;

        let grain_seeds = Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        };
        let preview_no_feeding = game
            .preview_harvest(&grain_seeds, None)
            .expect("preview harvest without feeding");
        assert_eq!(
            preview_no_feeding.players[0].supply.wood, 0,
            "field-only preview does not fire feeding relief"
        );
        assert_eq!(
            preview_no_feeding.players[0].supply.clay, 0,
            "field-only preview does not fire feeding relief"
        );

        let feeding_plans = vec![FeedingPlan::default(); 2];
        let preview_with_feeding = game
            .preview_harvest(&grain_seeds, Some(&feeding_plans))
            .expect("preview harvest with feeding");
        assert_eq!(
            preview_with_feeding.players[0].supply.wood, 1,
            "feeding preview projects D076 wood gain on discarded clone"
        );
        assert_eq!(
            preview_with_feeding.players[0].supply.clay, 1,
            "feeding preview projects D076 clay gain on discarded clone"
        );
        assert_eq!(
            game.public.players[0].supply.wood, 0,
            "preview does not mutate live game"
        );
        assert_eq!(
            game.public.players[0].supply.clay, 0,
            "preview does not mutate live game"
        );

        game.apply_with_harvest_policy(grain_seeds, &SimpleHarvestDetails)
            .expect("live round-4 harvest via apply_with_harvest_policy");
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.players[0].supply.food, 0);
        assert_eq!(game.public.players[0].begging, 0);
        assert_eq!(game.public.players[0].supply.wood, 1);
        assert_eq!(game.public.players[0].supply.clay, 1);
        assert_eq!(game.public.players[1].supply.wood, 0);
        assert_eq!(game.public.players[1].supply.clay, 0);
    }
}
