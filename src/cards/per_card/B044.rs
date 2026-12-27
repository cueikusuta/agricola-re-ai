// B044 ひな小屋 (Chick Stable) - per-card definition (Issue #2796, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「現在のラウンドに3と4を足し、それぞれのラウンドスペースに食料2ずつ置く。
//     各ラウンドのはじめにそれらの食料を得る。」
// Add 3 and 4 to the current round, and place 2 food on each of those round
// spaces. At the beginning of each of those rounds, take that food.
//
// Cost: 1 wood OR 1 clay (ledger 「1 木/1 レンガ」, spec cost_expr one_of),
// expressed with the existing OnPlayPayAlternativeCost vocabulary (same
// family as B043 料理店). The placement rides the existing
// OnPlayPlaceOnRoundSpaces + StartRoundCollectOwnRoundSpace pair, so the
// round-start collection is automatic and ledger-driven; no new engine
// vocabulary is needed. Rounds beyond the 14-round game are discarded by the
// shared RoundSpaceTargets::resolve / schedule_round_space_delivery rules
// (docs/vocab-design/future-round-deliveries.md §4.4, Official Revised Rules
// p.6 / Appendix p.2). Spec: data/bga-card-specs/B044.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B044 ひな小屋 (Chick Stable).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B044".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Wood, 1)], vec![(Good::Clay, 1)]],
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![3, 4]),
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 2,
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
        all_per_card_definitions, apply_minor_choice, can_play, validate_minor_choice, CardEffect,
        CardKind, CardSet, RoundSpaceTargets,
    };
    use crate::model::{Good, Player, RoundSpacePayload};
    use std::collections::{BTreeMap, BTreeSet};

    fn b044_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    #[test]
    fn b044_definition_matches_the_printed_card() {
        let definition = card_definition();
        assert_eq!(definition.id, "B044");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        // The printed cost is the OR pair 1 wood / 1 clay, not a fixed cost.
        assert_eq!(definition.cost, vec![]);
        assert_eq!(definition.points, 0);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 1)], vec![(Good::Clay, 1)]],
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Offsets(vec![3, 4]),
                    payloads: vec![RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 2,
                    }],
                    action: None,
                    from_supply: false,
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
    }

    #[test]
    fn b044_is_collected_by_the_generated_per_card_registration() {
        // build.rs collects src/cards/per_card/*.rs automatically; the card
        // must reach the band-A pool through all_per_card_definitions().
        assert!(all_per_card_definitions()
            .iter()
            .any(|card| card.id == "B044"));
    }

    /// Pays the printed `def.cost` (empty for B044) and runs the on-play
    /// dispatch for a single player, mirroring the B043 harness in
    /// src/cards/place_on_round_spaces_tests.rs. The OR cost itself is a
    /// play-time choice and is exercised separately via validate/apply below
    /// and through the engine's PlayMinorChoice arm.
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

    /// `B044-normal`: a round-5 play marks the round spaces of rounds 8 and 9
    /// with 2 food each, and each marking is collected at the start of its
    /// own round.
    #[test]
    fn b044_normal_marks_rounds_plus_3_and_4_and_collects() {
        let set = b044_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, "B044", 5).unwrap();

        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![8, 9], "current+3 and current+4 are marked");
        for round in [8_u8, 9] {
            assert_eq!(p.round_space_deliveries.get(&round).map(Vec::len), Some(1));
            assert_eq!(
                p.round_space_deliveries.get(&round).unwrap()[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 2,
                },
                "each marked round carries 2 food"
            );
            assert_eq!(
                p.round_space_deliveries.get(&round).unwrap()[0].card_id,
                "B044"
            );
        }

        // 「各ラウンドのはじめにそれらの食料を得る」: collect at each round start.
        collect_round(&set, &mut p, 8);
        assert_eq!(p.supply.food, 2);
        collect_round(&set, &mut p, 9);
        assert_eq!(p.supply.food, 4);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// The game has 14 rounds (Official Revised Rules p.6); a marking past
    /// round 14 is discarded, never clamped onto round 14 (V09 design
    /// doc §4.4, spec note "rounds past 14 are discarded"). A round-11 play
    /// still marks the remaining round 14; a round-12 play marks nothing.
    ///
    /// Note: data/bga-card-tests/B044.json case `B044-late` expects
    /// `marked_rounds: [15]` for a round-12 play, which contradicts the
    /// spec JSON note and the shared round-14 discard rule; the engine
    /// contract pinned here is the discard rule.
    #[test]
    fn b044_late_play_discards_markings_past_round_14() {
        let set = b044_set();

        // Round 11: current+3 = 14 fits, current+4 = 15 is discarded.
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, "B044", 11).unwrap();
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![14], "only round 14 is left to mark");
        assert_eq!(p.round_space_deliveries.get(&14).map(Vec::len), Some(1));

        // Round 12: current+3 = 15 and current+4 = 16 are both past 14.
        let mut p = Player::new(0, 0);
        p.supply.clay = 1;
        play_card_in_round(&set, &mut p, "B044", 12).unwrap();
        assert!(
            p.round_space_deliveries.is_empty(),
            "rounds 15 and 16 do not exist, so nothing is marked"
        );
    }

    /// The printed cost is 1 wood OR 1 clay: legality and the paid branch.
    #[test]
    fn b044_alternative_cost_is_one_wood_or_one_clay() {
        let set = b044_set();
        let card = set.definition("B044").unwrap();

        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        p.supply.clay = 0;
        assert!(can_play(&set, card, &p, 1, 0), "1 wood pays option 0");
        p.supply.wood = 0;
        p.supply.clay = 1;
        assert!(can_play(&set, card, &p, 1, 0), "1 clay pays option 1");
        p.supply.wood = 0;
        p.supply.clay = 0;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "without wood and clay the play is illegal"
        );

        // The engine's choice validates and pays exactly one whole branch.
        p.supply.wood = 1;
        p.supply.clay = 1;
        validate_minor_choice(card, &p, 0).expect("option 0 = 1 wood");
        validate_minor_choice(card, &p, 1).expect("option 1 = 1 clay");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay 1 clay");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 1, "the clay branch never touches the wood");
    }

    /// Engine production path (A004 幅木's proven fixture shape): fixed
    /// 7+7 hands per seat, B044 played from seat 0's hand through the
    /// Meeting Place action with an explicit choice index, the chosen clay
    /// paid, and the round-space markings on the owner.
    #[test]
    fn b044_production_play_marks_round_spaces() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game, Space};

        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec!["B044".to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 7 && card.id != "B044" {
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
        .expect("B044 scenario game setup");
        game.public.players[0].supply.clay = 1;

        let action = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: "B044".to_owned(),
                option: 1,
            },
        };
        game.apply(action).expect("playing B044 should succeed");

        let owner = &game.public.players[0];
        assert_eq!(owner.supply.clay, 0, "the clay branch is paid");
        assert_eq!(owner.supply.wood, 0, "the wood branch stays untouched");
        assert!(
            owner.played_cards.iter().any(|id| id == "B044"),
            "B044 stays in the played area"
        );
        let marked: Vec<u8> = owner.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![4, 5], "a round-1 play marks rounds 4 and 5");
        for round in [4_u8, 5] {
            assert_eq!(
                owner.round_space_deliveries.get(&round).unwrap()[0].payload,
                RoundSpacePayload::Good {
                    good: Good::Food,
                    amount: 2,
                }
            );
        }
    }
}
