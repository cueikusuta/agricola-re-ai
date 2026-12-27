// D022 労働許可証 (Work Permit) - per-card definition (Issue #3591).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv `card_text`, authoritative):
//   「現在のラウンド数に持っている建設資材の数を加え、対応するラウンドに
//     ストックの人物を1人置く。そのラウンドで、あなたはその人物を配置できる。」
// Add the number of building materials in stock (wood + clay + reed + stone)
// to the current round and place 1 person from supply on that round space;
// that person may be placed in that round only.
//
// Cost: 1 food. Printed points: 0. Prerequisite: at least 1 building material
// in the owner's stock (`CardRequirement::MinimumBuildingMaterials(1)` — the
// combined wood/clay/reed/stone reading already shared with B018 草地鍬 and
// recorded in `src/cards/types.rs`). Post-play destination: `played_area`
// (`docs/rule-decisions.md` Issue #715: only minor improvements 001-009 pass
// left; 010 and later remain face-up in the owner's played area).
//
// Rulings & sources checked (AGENTS.md #3):
// - Primary (official printed text): ledger row D022
//   (`data/bga-card-base-ledger.csv`) and `data/bga-card-specs/D022.json`.
// - In-repo decisions: `docs/rule-decisions.md` Issue #715 (2026-12-13,
//   `post_play: played_area`) and 2026-12-24 (temporary person from supply
//   returns to supply at round end via `ReturnToSupply`, excluded from family
//   headcount, harvest feeding, and family-size scoring).
// - Secondary / unofficial corroborating sources:
//   - Agricola (Revised Edition) Unofficial Compendium v4.1 (en, unofficial,
//     https://www.scribd.com/document/749914746/Agricola-Revised-Edition-Unofficial-Compendium-v4-1):
//     cost 1F, req at least 1 building resource in supply, add 1 to current
//     round per building resource held and place 1 person from supply on that
//     round space; usable in that round.
//   - AgricolaDB D022 (ja, unofficial, https://db.agricolajp.dev/AG2/card/D022/):
//     same cost, prerequisite, and printed text (Consul Dirigens / D deck).
//   - BGA bug report #107378 (https://en.boardgamearena.com/bug?id=107378,
//     2023-12-14, display-color bug only): corroborates placing the marker
//     worker onto the computed future round space.
//
// Scope / existing-foundation status (AGENTS.md #3, honest boundary):
// - On play, the prerequisite, food cost, `played_area` retention, and future
//   round marker scheduling (`RoundSpaceTargets::ConstructionMaterialsInStock`
//   with overflow > 14 discarded) run end-to-end through the engine.
// - At the marked round start, `Game::start_round` promotes the action-less
//   `RoundSpacePayload::Marker` delivery into `work_quota` plus a
//   `PublicState::temporary_workers` entry (shared with A022 電報). The
//   person is usable only in that round and returns to the supply at the next
//   round boundary.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`. `verified_band_d_cards()` chains D022 by exact
// id and `verified_band_a_cards()` drops D022 by exact id (the D015/D056/D114/
// D145 shape), so each registered pool receives D022 exactly once.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for D022 労働許可証 (Work Permit).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D022".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumBuildingMaterials(1),
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::ConstructionMaterialsInStock,
                payloads: vec![RoundSpacePayload::Marker],
                action: None,
                from_supply: false,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, prerequisites_met,
        verified_band_a_cards, verified_band_d_cards, CardEffect, CardKind, CardRequirement,
        PostPlayDestination, RoundSpaceTargets,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, RoundSpacePayload, Space};
    use crate::worker_placement_ops::{
        grant_temporary_worker_to_seat, return_round_temporary_workers,
        seat_family_count_for_feeding, seat_temporary_workers_remaining,
        seat_total_placeable_workers, take_next_seat_worker_kind, TemporaryWorkerReturnPolicy,
        WorkerTokenKind,
    };
    use serde_json::Value;

    const CARD: &str = "D022";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D022.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D022.json"
    ));

    fn d022_game(seed: u64) -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(CARD).is_some(),
            "D022 must join the 2-player game pool through band D"
        );
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::MinorImprovement && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        minors.sort();
        let mut occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == CardKind::Occupation)
            .map(|card| card.id.clone())
            .collect();
        occupations.sort();
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(CARD.to_owned());
        hands[0].extend(minors.iter().take(6).cloned());
        hands[0].extend(occupations.iter().take(7).cloned());
        hands[1].extend(minors.iter().skip(6).take(7).cloned());
        hands[1].extend(occupations.iter().skip(7).take(7).cloned());
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .expect("D022 game setup")
    }

    fn fill_one(game: &mut Game) {
        let seat = game.public.active_player;
        let legal = game.legal_spaces();
        let preferred: &[Space] = if seat == 0 {
            &[Space::DayLaborer, Space::Fishing, Space::GrainSeeds]
        } else {
            &[
                Space::Forest,
                Space::ClayPit,
                Space::ReedBank,
                Space::DayLaborer,
                Space::Fishing,
                Space::GrainSeeds,
            ]
        };
        let space = preferred
            .iter()
            .copied()
            .find(|space| legal.contains(space))
            .expect("neutral filler space");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("filler placement is legal");
    }

    fn advance(game: &mut Game, target_round: u8) {
        let mut moves = 0;
        while game.public.round < target_round {
            moves += 1;
            assert!(moves < 240, "filler loop did not converge");
            fill_one(game);
        }
        assert_eq!(game.public.active_player, 0, "seat 0 should open round");
    }

    fn clear_building_materials(player: &mut Player) {
        for good in [Good::Wood, Good::Clay, Good::Stone, Good::Reed] {
            player.supply.set(good, 0);
        }
    }

    fn play_d022(game: &mut Game) -> Result<(), String> {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.into(),
            },
        })
        .map(|_| ())
    }

    #[test]
    fn d022_definition_shape_matches_ledger_and_spec() {
        let def = card_definition();
        assert_eq!(def.id, CARD);
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Food, 1)]);
        assert_eq!(def.points, 0);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumBuildingMaterials(1),
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::ConstructionMaterialsInStock,
                    payloads: vec![RoundSpacePayload::Marker],
                    action: None,
                    from_supply: false,
                },
            ]
        );

        let spec: Value = serde_json::from_str(SPEC).expect("valid D022 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["play"]["cost"][0]["good"], "food");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);

        let contract: Value = serde_json::from_str(CONTRACT).expect("valid D022 test contract");
        assert_eq!(contract["card_id"], CARD);
        assert_eq!(contract["cases"][0]["id"], "D022-normal");
        assert_eq!(contract["cases"][0]["expected"]["play_allowed"], true);
        assert_eq!(
            contract["cases"][0]["expected"]["place_person_on_target_round"],
            true
        );
    }

    #[test]
    fn d022_is_collected_and_registered_once_in_band_d_and_game_sets() {
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D022 exactly once"
        );
        assert_eq!(
            verified_band_d_cards()
                .into_iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "band D must chain D022 exactly once"
        );
        assert!(
            !verified_band_a_cards().iter().any(|card| card.id == CARD),
            "band A must drop D022 so it is not duplicated"
        );
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            assert_eq!(
                set.definitions
                    .iter()
                    .filter(|card| card.id == CARD)
                    .count(),
                1,
                "D022 must appear exactly once in the {players}-player card set"
            );
        }
    }

    #[test]
    fn d022_prerequisite_requires_building_material_and_food_cost() {
        let set = card_set_for_game(2, true);
        let def = set.definition(CARD).expect("D022 registered").clone();
        let mut player = Player::new(0, 3);

        player.supply.set(Good::Food, 1);
        assert!(!prerequisites_met(&set, &def, &player, 3));
        assert!(!can_play(&set, &def, &player, 3, 0));

        for good in [Good::Wood, Good::Clay, Good::Stone, Good::Reed] {
            clear_building_materials(&mut player);
            player.supply.set(good, 1);
            player.supply.set(Good::Food, 1);
            assert!(
                prerequisites_met(&set, &def, &player, 3),
                "{good:?} alone must satisfy the building-material prerequisite"
            );
            assert!(
                can_play(&set, &def, &player, 3, 0),
                "{good:?} plus 1 food must allow playing D022"
            );
        }

        clear_building_materials(&mut player);
        player.supply.set(Good::Wood, 1);
        player.supply.set(Good::Food, 0);
        assert!(prerequisites_met(&set, &def, &player, 3));
        assert!(
            !can_play(&set, &def, &player, 3, 0),
            "food cost 1 must still gate playing D022"
        );
    }

    #[test]
    fn d022_target_round_adds_building_materials_and_discards_past_14() {
        let targets = RoundSpaceTargets::ConstructionMaterialsInStock;
        let mut player = Player::new(0, 3);

        assert_eq!(targets.resolve(3, &player), vec![None]);

        player.supply.set(Good::Wood, 2);
        assert_eq!(targets.resolve(3, &player), vec![Some(5)]);

        player.supply.set(Good::Clay, 1);
        player.supply.set(Good::Stone, 1);
        player.supply.set(Good::Reed, 1);
        assert_eq!(targets.resolve(3, &player), vec![Some(8)]);

        // Exactly round 14 is kept; round 15+ is discarded.
        clear_building_materials(&mut player);
        player.supply.set(Good::Wood, 4);
        assert_eq!(targets.resolve(10, &player), vec![Some(14)]);
        assert_eq!(targets.resolve(11, &player), vec![None]);

        clear_building_materials(&mut player);
        player.supply.set(Good::Stone, 1);
        assert_eq!(targets.resolve(14, &player), vec![None]);
    }

    #[test]
    fn d022_play_pays_food_stays_in_played_area_and_marks_target_round() {
        let mut game = d022_game(22);
        advance(&mut game, 3);
        clear_building_materials(&mut game.public.players[0]);
        game.public.players[0].supply.set(Good::Food, 1);
        game.public.players[0].supply.set(Good::Wood, 2);
        game.public.players[0].supply.set(Good::Clay, 1);

        play_d022(&mut game).expect("D022 play succeeds");

        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 0, "food cost paid");
        assert_eq!(player.supply.get(Good::Wood), 2, "wood is counted not paid");
        assert_eq!(player.supply.get(Good::Clay), 1, "clay is counted not paid");
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(!game.cards.hands[0].iter().any(|id| id == CARD));

        let deliveries = &player.round_space_deliveries;
        assert_eq!(
            deliveries.keys().copied().collect::<Vec<_>>(),
            vec![6],
            "round 3 + 3 building materials marks round 6"
        );
        assert_eq!(deliveries[&6].len(), 1);
        let entry = &deliveries[&6][0];
        assert_eq!(entry.card_id, CARD);
        assert_eq!(entry.payload, RoundSpacePayload::Marker);
        assert_eq!(entry.action, None);
    }

    #[test]
    fn d022_play_overflow_past_round_14_schedules_no_marker() {
        let mut game = d022_game(22);
        advance(&mut game, 3);
        clear_building_materials(&mut game.public.players[0]);
        game.public.players[0].supply.set(Good::Food, 1);
        game.public.players[0].supply.set(Good::Wood, 12);

        play_d022(&mut game).expect("D022 play succeeds even when target > 14");

        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 0, "food cost paid");
        assert_eq!(player.supply.get(Good::Wood), 12);
        assert!(player.played_cards.iter().any(|id| id == CARD));
        assert!(
            player.round_space_deliveries.is_empty(),
            "round 3 + 12 = 15 (> 14) must be discarded"
        );
    }

    #[test]
    fn d022_play_rejected_without_building_material() {
        let mut game = d022_game(22);
        advance(&mut game, 3);
        clear_building_materials(&mut game.public.players[0]);
        game.public.players[0].supply.set(Good::Food, 1);

        assert!(
            play_d022(&mut game).is_err(),
            "D022 must be rejected when the owner has no building material"
        );

        let player = &game.public.players[0];
        assert_eq!(player.supply.get(Good::Food), 1, "food untouched");
        assert!(!player.played_cards.iter().any(|id| id == CARD));
        assert!(game.cards.hands[0].iter().any(|id| id == CARD));
        assert!(player.round_space_deliveries.is_empty());
    }

    #[test]
    fn d022_temporary_worker_lifecycle() {
        let mut game = Game::new(Config {
            players: 2,
            seed: 22,
            ..Config::default()
        });

        // At the marked round start, D022 grants 1 temporary worker (ReturnToSupply).
        grant_temporary_worker_to_seat(
            &mut game.public,
            0,
            CARD,
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );

        // Feeding and family size remain 2 (temporary worker excluded).
        assert_eq!(seat_family_count_for_feeding(&game.public, 0), 2);
        assert_eq!(game.public.work_quota[0], 2);
        assert_eq!(seat_total_placeable_workers(&game.public, 0), 3);
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);

        // Placement order: regular family members first, then D022 temporary worker.
        assert_eq!(
            take_next_seat_worker_kind(&mut game.public, 0),
            Some(WorkerTokenKind::RegularFamily)
        );
        game.public.workers_placed[0] = 2;
        assert_eq!(
            take_next_seat_worker_kind(&mut game.public, 0),
            Some(WorkerTokenKind::Temporary {
                source_card_id: CARD.to_owned(),
                return_policy: TemporaryWorkerReturnPolicy::ReturnToSupply,
            })
        );
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 0);

        // Round-end return clears temporary workers and records ReturnToSupply.
        grant_temporary_worker_to_seat(
            &mut game.public,
            0,
            CARD,
            TemporaryWorkerReturnPolicy::ReturnToSupply,
        );
        let summary = return_round_temporary_workers(&mut game.public);
        assert_eq!(summary.temp_returned_to_supply, vec![(0, CARD.to_owned())]);
        assert!(summary.temp_removed_from_game.is_empty());
        assert!(game.public.temporary_workers.is_empty());
    }

    #[test]
    fn d022_marked_round_grants_temporary_worker_from_supply() {
        let mut game = d022_game(22);
        advance(&mut game, 3);
        clear_building_materials(&mut game.public.players[0]);
        game.public.players[0].supply.set(Good::Food, 1);
        game.public.players[0].supply.set(Good::Wood, 2);
        game.public.players[0].supply.set(Good::Clay, 1);

        play_d022(&mut game).expect("D022 play succeeds");

        advance(&mut game, 6);
        assert_eq!(game.public.round, 6);
        assert_eq!(
            game.public.work_quota[0], 3,
            "the marked round adds one temporary person to the owner's quota"
        );
        assert_eq!(
            game.public.temporary_workers.get(&0),
            Some(&vec![(
                CARD.to_owned(),
                TemporaryWorkerReturnPolicy::ReturnToSupply
            )])
        );
        assert_eq!(seat_temporary_workers_remaining(&game.public, 0), 1);
        assert!(
            !game.public.players[0]
                .round_space_deliveries
                .contains_key(&6),
            "the round-start marker is consumed by the promotion"
        );
    }
}
