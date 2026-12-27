// D045 羊の井戸 (Sheep Well) - per-card definition (Issue #3086, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「あなたが飼っている羊と同数まで、この先のラウンドスペースに食料1ずつ置く。
//     これらのラウンドのはじめにその食料を得る。」
// Place 1 food on each of the upcoming round spaces, up to the number of
// sheep you keep; at the start of each of those rounds, take that food.
//
// Cost: 2 stone, 2 printed points, no prerequisite (ledger row D045).
// On play, the sheep count N is read once from the owner's farm and 1 food
// is placed on each of the next N consecutive round spaces (offsets 1..=N
// from the play round; rounds past 14 are discarded by the shared resolve
// rule). Collection at each round start rides the same
// OnPlayPlaceOnRoundSpaces + StartRoundCollectOwnRoundSpace pair B044 uses,
// so no new engine vocabulary is needed: the count source is the existing
// RoundCountSource::SheepOwned behind RoundSpaceTargets::DynamicNextN.
// Spec: data/bga-card-specs/D045.json; contract cases:
// data/bga-card-tests/D045.json (`D045-cost-prereq`). The ledger keeps
// `implementation_status: not_started` for this wave and the spec JSON must
// match the ledger (`scripts/validate_bga_card_specs.py`), so the status
// flip is left to the batch step that owns the ledger CSV.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundCountSource, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for D045 羊の井戸 (Sheep Well).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D045".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Stone, 2)],
        points: 2,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::DynamicNextN {
                    source: RoundCountSource::SheepOwned,
                },
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }],
                action: None,
                from_supply: false,
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::{dispatch_play, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
        PostPlayDestination, RoundCountSource, RoundSpaceTargets,
    };
    use crate::model::{Animal, Good, Pasture, Player, RoundSpacePayload};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "D045";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D045.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D045.json"
    ));

    fn d045_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A player keeping `sheep` sheep in pastures sized to hold them: a plain
    /// pasture holds 2 animals per cell (no stable, no bonus), so the cell
    /// count is `ceil(sheep / 2)`. Over-capacity fixtures are not legal farms.
    fn owner_with_sheep(sheep: u32) -> Player {
        let mut player = Player::new(0, 0);
        let cell_count = sheep.div_ceil(2).max(1) as usize;
        player.pastures.push(Pasture {
            id: 0,
            cells: (2..2 + cell_count).collect(),
            animal: Some(Animal::Sheep),
            quantity: sheep,
        });
        player
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d045_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Stone, 2)]);
        assert_eq!(definition.points, 2);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::DynamicNextN {
                        source: RoundCountSource::SheepOwned,
                    },
                    payloads: vec![RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D045 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "stone", "amount": 2 }])
        );
        assert_eq!(spec["play"]["printed_points"], 2);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D045 contract");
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
        assert!(
            contract.contains(&"D045-cost-prereq"),
            "D045-cost-prereq must stay"
        );
    }

    // Issue #3086 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn d045_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(), which verified_band_a_cards() chains:
    // the registered game set must therefore contain D045 at every count.
    #[test]
    fn d045_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D045 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert_eq!(card.cost, vec![(Good::Stone, 2)]);
            assert_eq!(card.points, 2);
        }
    }

    // ---------------- play legality ----------------

    /// The printed cost is 2 stone and there is no prerequisite: any round
    /// is legal once the stone is in stock.
    #[test]
    fn d045_needs_two_stone_and_no_round_gate() {
        let set = d045_set();
        let card = set.definition(CARD).expect("D045 in set");
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Stone, 2);
        assert!(can_play(&set, card, &player, 1, 0), "round 1 is legal");
        assert!(can_play(&set, card, &player, 14, 0), "round 14 is legal");

        player.supply.set(Good::Stone, 1);
        assert!(
            !can_play(&set, card, &player, 1, 0),
            "one stone short of the printed cost"
        );
        let empty = Player::new(0, 0);
        assert!(!can_play(&set, card, &empty, 1, 0), "stone cost required");
    }

    // ---------------- dispatch harness (B044 shape) ----------------

    /// Pays the printed `def.cost` and runs the on-play dispatch for a
    /// single player, mirroring the B044 harness.
    fn play_card_in_round(
        set: &CardSet,
        player: &mut Player,
        card_id: &str,
        round: u8,
    ) -> Result<(), String> {
        let def = set
            .definition(card_id)
            .ok_or_else(|| format!("missing card {card_id}"))?;
        if !can_play(set, def, player, round, 0) {
            return Err(format!("cannot play {card_id}"));
        }
        for &(good, amount) in &def.cost {
            let cur = player.supply.get(good);
            player.supply.set(good, cur - amount);
        }
        player.played_cards.push(card_id.to_owned());
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_play(
            set,
            0,
            card_id,
            0,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
            false,
        )?;
        *player = players.into_iter().next().unwrap();
        Ok(())
    }

    /// Runs the round-start automatic collection for a single player.
    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = crate::cards::CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &used_spaces,
            &mut accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .unwrap();
        *player = players.into_iter().next().unwrap();
    }

    fn marked_rounds(player: &Player) -> Vec<u8> {
        player.round_space_deliveries.keys().copied().collect()
    }

    fn assert_food_marking(player: &Player, round: u8) {
        let deliveries = player
            .round_space_deliveries
            .get(&round)
            .unwrap_or_else(|| panic!("round {round} must be marked"));
        assert_eq!(deliveries.len(), 1, "one delivery on round {round}");
        assert_eq!(
            deliveries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            },
            "round {round} carries 1 food"
        );
        assert_eq!(deliveries[0].card_id, CARD);
    }

    // ---------------- placement and collection ----------------

    /// `D045-normal`: 3 sheep kept, played in round 2, marks the next 3
    /// consecutive round spaces (rounds 3, 4, 5) with 1 food each, and each
    /// marking is collected at the start of its own round.
    #[test]
    fn d045_marks_the_next_n_round_spaces_and_collects() {
        let set = d045_set();
        let mut player = owner_with_sheep(3);
        player.supply.set(Good::Stone, 2);
        play_card_in_round(&set, &mut player, CARD, 2).unwrap();

        assert_eq!(player.supply.get(Good::Stone), 0, "the stone is paid");
        assert_eq!(marked_rounds(&player), vec![3, 4, 5]);
        for round in [3_u8, 4, 5] {
            assert_food_marking(&player, round);
        }

        // 「これらのラウンドのはじめにその食料を得る」: collect at each
        // round start, 1 food per marked round.
        collect_round(&set, &mut player, 3);
        assert_eq!(player.supply.food, 1);
        collect_round(&set, &mut player, 4);
        assert_eq!(player.supply.food, 2);
        collect_round(&set, &mut player, 5);
        assert_eq!(player.supply.food, 3);
        assert!(player.round_space_deliveries.is_empty());
    }

    /// The count is read once at play time: sheep gained or lost afterwards
    /// do not change the schedule.
    #[test]
    fn d045_count_is_fixed_at_play_time() {
        let set = d045_set();
        let mut player = owner_with_sheep(2);
        player.supply.set(Good::Stone, 2);
        play_card_in_round(&set, &mut player, CARD, 1).unwrap();
        assert_eq!(marked_rounds(&player), vec![2, 3]);

        // Losing the sheep afterwards must not unmark the schedule.
        player.pastures[0].quantity = 0;
        assert_eq!(marked_rounds(&player), vec![2, 3]);
        collect_round(&set, &mut player, 2);
        assert_eq!(player.supply.food, 1);
    }

    /// With no sheep kept, N = 0 and nothing is placed; the card still
    /// lands in the played area.
    #[test]
    fn d045_with_no_sheep_marks_nothing() {
        let set = d045_set();
        let mut player = Player::new(0, 0);
        player.supply.set(Good::Stone, 2);
        play_card_in_round(&set, &mut player, CARD, 1).unwrap();
        assert!(player.round_space_deliveries.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
    }

    /// The game has 14 rounds; markings past round 14 are discarded, never
    /// clamped onto round 14. 5 sheep played in round 12 marks only rounds
    /// 13 and 14; a round-14 play marks nothing.
    #[test]
    fn d045_late_play_discards_markings_past_round_14() {
        let set = d045_set();

        let mut player = owner_with_sheep(5);
        player.supply.set(Good::Stone, 2);
        play_card_in_round(&set, &mut player, CARD, 12).unwrap();
        assert_eq!(marked_rounds(&player), vec![13, 14]);
        for round in [13_u8, 14] {
            assert_food_marking(&player, round);
        }

        let mut last = owner_with_sheep(4);
        last.supply.set(Good::Stone, 2);
        play_card_in_round(&set, &mut last, CARD, 14).unwrap();
        assert!(
            last.round_space_deliveries.is_empty(),
            "no future round space exists after round 14"
        );
    }

    // ---------------- engine production path ----------------

    /// Engine production path (B044's proven fixture shape): fixed 7+7
    /// hands per seat, D045 played from seat 0's hand through the Meeting
    /// Place action, the 2 stone paid, and the round-space markings on the
    /// owner for the sheep kept at play time.
    #[test]
    fn d045_production_play_marks_round_spaces() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec![CARD.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != CARD {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 7 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 14
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("D045 scenario game setup");
        let owner = &mut game.public.players[0];
        owner.supply.stone = 2;
        owner.farm[2].tile = crate::model::Tile::Pasture { id: 0 };
        owner.farm[3].tile = crate::model::Tile::Pasture { id: 1 };
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![2],
            animal: Some(Animal::Sheep),
            quantity: 2,
        });
        owner.pastures.push(Pasture {
            id: 1,
            cells: vec![3],
            animal: Some(Animal::Sheep),
            quantity: 1,
        });
        for cell in [2usize, 3usize] {
            owner.fences.extend(crate::model::cell_edges(cell));
        }

        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        };
        game.apply(action).expect("playing D045 should succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.stone, 0, "the 2 stone are paid");
        assert!(
            owner.played_cards.iter().any(|id| id == CARD),
            "D045 stays in the played area"
        );
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(
            marked,
            vec![2, 3, 4],
            "a round-1 play with 3 sheep marks 2-4"
        );
        for round in [2_u8, 3, 4] {
            assert_eq!(
                owner.round_space_deliveries.get(&round).unwrap()[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 1,
                }
            );
        }
    }
}
