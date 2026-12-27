// B119 杣人 (Lumberjack) - per-card definition (Issue #3194).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「このカードを出したときすぐに木材1を得る。さらに、この先のラウンドスペースに、
//     すでに建設した柵の本数分先まで木材1ずつ置く。各ラウンドのはじめにその木材を得る。」
// On play, immediately gain 1 wood; then place 1 wood on each of the next
// round spaces, up to the number of fences already built (the count is read
// at play time); collect each placed wood at the start of its own round.
//
// Cost: none, 0 printed points, no prerequisite (ledger row B119; eligible
// 2/3/4 players = yes). The fence count is the standing fence total at play
// time, so the placement half reuses the A047 格子垣 vocabulary
// (`RoundSpaceTargets::PerFenceBuilt` behind the shared
// OnPlayPlaceOnRoundSpaces + StartRoundCollectOwnRoundSpace pair) — no new
// engine vocabulary is needed. The wood materialises from the general
// supply (`from_supply: false`), like every other place-on-round-space card.
//
// The legacy `HardCluster2Card::B119Lumberjack` arm in
// src/hard_cluster_2_ops.rs remains for serde/replay compatibility with old
// saves, but its definition left `cluster_two_cards()` — this file is the
// canonical definition and rejoins the band-A chain (and with it the
// default registry deal pool, per ledger eligibility) through build.rs.
// Spec: data/bga-card-specs/B119.json; contract cases:
// data/bga-card-tests/B119.json (`B119-on-play-wood`,
// `B119-place-wood-future-spaces-by-fences`,
// `B119-round-start-gain-wood-from-spaces`). The ledger keeps
// `implementation_status: not_started` and this task forbids ledger CSV
// edits, so the status flip is left to the batch step that owns the CSV.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B119 杣人 (Lumberjack).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B119".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: 1,
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::PerFenceBuilt,
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Wood,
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
        PostPlayDestination, RoundSpaceTargets,
    };
    use crate::model::{Good, Pasture, Player, RoundSpacePayload, Tile};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "B119";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B119.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B119.json"
    ));

    fn b119_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A player standing on `count` fence segments. The placement half only
    /// reads the fence total (`fences.len()`), so distinct synthetic edges
    /// stand in for a built pasture here.
    fn owner_with_fences(count: u32) -> Player {
        let mut player = Player::new(0, 0);
        for i in 0..count {
            let a = i as u8;
            player.fences.insert((a, a + 1));
        }
        player
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn b119_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::PerFenceBuilt,
                    payloads: vec![RoundSpacePayload::Good {
                        good: Good::Wood,
                        amount: 1,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B119 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "杣人");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B119 contract");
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
        assert_eq!(
            contract,
            vec![
                "B119-on-play-wood",
                "B119-place-wood-future-spaces-by-fences",
                "B119-round-start-gain-wood-from-spaces",
            ]
        );
    }

    // Issue #3194 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn b119_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
    }

    // build.rs collects src/cards/per_card/*.rs into
    // all_per_card_definitions(), which verified_band_a_cards() chains: the
    // registered game set must therefore contain B119 at every count.
    #[test]
    fn b119_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("B119 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert_eq!(card.cost, vec![]);
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- play legality ----------------

    /// The printed card has no cost and no prerequisite: any round is legal.
    #[test]
    fn b119_needs_no_cost_and_no_round_gate() {
        let set = b119_set();
        let card = set.definition(CARD).expect("B119 in set");
        assert!(can_play(&set, card, &Player::new(0, 0), 1, 0), "round 1");
        assert!(can_play(&set, card, &Player::new(0, 0), 14, 0), "round 14");
    }

    // ---------------- dispatch harness (D045 shape) ----------------

    /// Pays nothing (no printed cost) and runs the on-play dispatch for a
    /// single player, mirroring the D045 harness.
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

    fn assert_wood_marking(player: &Player, round: u8) {
        let deliveries = player
            .round_space_deliveries
            .get(&round)
            .unwrap_or_else(|| panic!("round {round} must be marked"));
        assert_eq!(deliveries.len(), 1, "one delivery on round {round}");
        assert_eq!(
            deliveries[0].payload,
            RoundSpacePayload::Good {
                good: Good::Wood,
                amount: 1,
            },
            "round {round} carries 1 wood"
        );
        assert_eq!(deliveries[0].card_id, CARD);
    }

    // ---------------- placement and collection ----------------

    /// `B119-on-play-wood` + `B119-place-wood-future-spaces-by-fences` +
    /// `B119-round-start-gain-wood-from-spaces`: 3 fences built before the
    /// play, played in round 2 — the play immediately gains 1 wood, marks the
    /// next 3 consecutive round spaces (rounds 3, 4, 5) with 1 wood each, and
    /// each marking is collected at the start of its own round.
    #[test]
    fn b119_gains_one_wood_and_marks_fences_round_spaces_then_collects() {
        let set = b119_set();
        let mut player = owner_with_fences(3);
        play_card_in_round(&set, &mut player, CARD, 2).unwrap();

        assert_eq!(player.supply.wood, 1, "the printed immediate wood");
        assert_eq!(marked_rounds(&player), vec![3, 4, 5]);
        for round in [3_u8, 4, 5] {
            assert_wood_marking(&player, round);
        }

        // 「各ラウンドのはじめにその木材を得る」: collect at each round
        // start, 1 wood per marked round (1 immediate + 3 collected = 4).
        collect_round(&set, &mut player, 3);
        assert_eq!(player.supply.wood, 2);
        collect_round(&set, &mut player, 4);
        assert_eq!(player.supply.wood, 3);
        collect_round(&set, &mut player, 5);
        assert_eq!(player.supply.wood, 4);
        assert!(player.round_space_deliveries.is_empty());
    }

    /// The count is read once at play time: fences built afterwards do not
    /// change the schedule.
    #[test]
    fn b119_count_is_fixed_at_play_time() {
        let set = b119_set();
        let mut player = owner_with_fences(2);
        play_card_in_round(&set, &mut player, CARD, 1).unwrap();
        assert_eq!(marked_rounds(&player), vec![2, 3]);

        // Fences built after the play must not extend the schedule.
        player.fences.insert((7, 8));
        player.fences.insert((8, 9));
        assert_eq!(marked_rounds(&player), vec![2, 3]);
        collect_round(&set, &mut player, 2);
        assert_eq!(player.supply.wood, 2);
    }

    /// With no fences built, N = 0 and nothing is placed; the immediate wood
    /// still lands and the card stays in the played area.
    #[test]
    fn b119_with_no_fences_marks_nothing() {
        let set = b119_set();
        let mut player = Player::new(0, 0);
        play_card_in_round(&set, &mut player, CARD, 1).unwrap();
        assert!(player.round_space_deliveries.is_empty());
        assert_eq!(player.supply.wood, 1, "the immediate wood only");
        assert_eq!(player.played_cards, vec![CARD]);
    }

    /// The game has 14 rounds; markings past round 14 are discarded, never
    /// clamped onto round 14. 5 fences played in round 12 marks only rounds
    /// 13 and 14; a round-14 play marks nothing.
    #[test]
    fn b119_late_play_discards_markings_past_round_14() {
        let set = b119_set();

        let mut player = owner_with_fences(5);
        play_card_in_round(&set, &mut player, CARD, 12).unwrap();
        assert_eq!(marked_rounds(&player), vec![13, 14]);
        for round in [13_u8, 14] {
            assert_wood_marking(&player, round);
        }

        let mut last = owner_with_fences(4);
        play_card_in_round(&set, &mut last, CARD, 14).unwrap();
        assert!(
            last.round_space_deliveries.is_empty(),
            "no future round space exists after round 14"
        );
        assert_eq!(last.supply.wood, 1, "the immediate wood still lands");
    }

    // ---------------- engine production path ----------------

    /// Engine production path (D045's proven fixture shape): fixed 7+7
    /// hands per seat, B119 played from seat 0's hand through the Lessons
    /// action, the immediate wood granted, and the round-space markings on
    /// the owner for the fences built before the play.
    #[test]
    fn b119_production_play_marks_round_spaces() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec![CARD.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != CARD {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 7
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 14 && !hand0.contains(&card.id) {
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
        .expect("B119 scenario game setup");
        let owner = &mut game.public.players[0];
        let starting_wood = owner.supply.wood;
        // One fenced empty single-cell pasture on cell 14: four fence
        // segments, so a round-1 play schedules rounds 2-5.
        owner.farm[14].tile = Tile::Pasture { id: 0 };
        owner.pastures.push(Pasture {
            id: 0,
            cells: vec![14],
            animal: None,
            quantity: 0,
        });
        owner.fences.extend(crate::model::cell_edges(14));

        let action = Action {
            space: crate::model::Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        };
        game.apply(action).expect("playing B119 should succeed");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.wood,
            starting_wood + 1,
            "the printed immediate wood"
        );
        assert!(
            owner.played_cards.iter().any(|id| id == CARD),
            "B119 stays in the played area"
        );
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(
            marked,
            vec![2, 3, 4, 5],
            "a round-1 play with 4 fences marks 2-5"
        );
        for round in [2_u8, 3, 4, 5] {
            assert_eq!(
                owner.round_space_deliveries.get(&round).unwrap()[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Wood,
                    amount: 1,
                }
            );
        }
    }
}
