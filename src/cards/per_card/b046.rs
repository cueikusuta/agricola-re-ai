// B046 会館 (Club House) - per-card definition (Issue #2797).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B046 会館 (Club House).
///
/// Minor improvement, 1 printed point, no prerequisites. The printed play
/// cost is the OR-choice "3 木/2 レンガ" (ledger card_text and the spec's
/// `alternative_cost_notes`): `cost` stays empty and the choice rides
/// `OnPlayPayAlternativeCost` (A004 幅木 pattern — the engine validates and
/// pays exactly one whole branch). On play, place 1 food on each of the next
/// 4 round spaces and 1 stone on the round space after that (offsets 1-5,
/// one payload per target so the stone always rides the fifth offset); each
/// marked good is collected at the start of its round
/// (`StartRoundCollectOwnRoundSpace`). Rounds past the last one (14) are
/// dropped by `RoundSpaceTargets::resolve` without shifting the payload
/// list, so a late play simply schedules fewer placements.
/// Spec: data/bga-card-specs/B046.json. Test contract:
/// data/bga-card-tests/B046.json (B046-normal / B046-late).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B046".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Wood, 3)], vec![(Good::Clay, 2)]],
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5]),
                action: None,
                from_supply: false,
                payloads: vec![
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    },
                    RoundSpacePayload::Good {
                        good: Good::Stone,
                        amount: 1,
                    },
                ],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::{dispatch_play, dispatch_start_round};
    use crate::cards::{
        apply_minor_choice, can_play, validate_minor_choice, verified_band_a_cards,
        verified_band_b_cards, CardEffect, CardKind, CardSet, CardState, PostPlayDestination,
        RoundSpaceTargets,
    };
    use crate::model::{Good, Player, RoundSpacePayload};

    use super::card_definition;

    /// The band-A pool: build.rs auto-collection wires every per-card file
    /// into `all_per_card_definitions()`, which `verified_band_a_cards`
    /// appends (the registration route B014 鷹の塔 rides since Issue #2793),
    /// so every test below plays B046 from the pool it will be dealt from
    /// (and the definition lookup fails loudly if the wiring regresses).
    fn b046_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards(),
        }
    }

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
        let mut cards = CardState::default();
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

    fn collect_round(set: &CardSet, player: &mut Player, round: u8) {
        let mut cards = CardState::default();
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

    fn food(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Food,
            amount,
        }
    }

    fn stone(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Stone,
            amount,
        }
    }

    /// Definition parity with the printed card (ledger card_text and spec
    /// `identity`/`play`/`effects`): minor improvement, 1 printed point, no
    /// prerequisites, the printed OR cost "3 木/2 レンガ" as the A004-style
    /// alternative-cost choice, one placement of 4 food + 1 stone on the next
    /// five round spaces, and round-start collection.
    #[test]
    fn b046_definition_matches_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, "B046");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 1, "printed_points is 1");
        assert_eq!(
            card.cost,
            vec![],
            "the OR cost rides OnPlayPayAlternativeCost, not the base cost list"
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B046 prints no prerequisites"
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 3)], vec![(Good::Clay, 2)]],
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Offsets(vec![1, 2, 3, 4, 5]),
                    action: None,
                    from_supply: false,
                    payloads: vec![food(1), food(1), food(1), food(1), stone(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file's definition into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B046 is dealt in registry games (the shared route for every per-card
    /// file, band letter notwithstanding — B014 rides the same pool). The
    /// band-B pool chains no per-card definitions, so B046 must not appear
    /// there.
    #[test]
    fn b046_joins_the_band_a_per_card_route_and_not_band_b() {
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == "B046"),
            "B046 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == "B046"),
            "verified_band_b_cards chains no per-card definitions"
        );
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == "A071"),
            "the shared chain keeps the existing per-card definitions"
        );
    }

    /// `B046-normal`: played in round 3 the card marks rounds 4-7 with 1 food
    /// and round 8 with 1 stone, and every marking is collected at the start
    /// of its own round.
    #[test]
    fn b046_normal_marks_food_on_next_four_rounds_and_stone_on_the_fifth() {
        let set = b046_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 3; // covers the printed 3-wood branch of the OR cost
        play_card_in_round(&set, &mut p, "B046", 3).unwrap();

        for round in [4_u8, 5, 6, 7] {
            assert_eq!(
                p.round_space_deliveries.get(&round).map(Vec::len),
                Some(1),
                "round {round} must carry exactly one marking"
            );
            assert_eq!(p.round_space_deliveries[&round][0].payload, food(1));
        }
        assert_eq!(
            p.round_space_deliveries[&8][0].payload,
            stone(1),
            "the stone rides the round after the four food rounds"
        );
        assert_eq!(p.round_space_deliveries.len(), 5);

        // Each marking is collected at the start of its own round.
        collect_round(&set, &mut p, 4);
        assert_eq!(p.supply.food, 1);
        collect_round(&set, &mut p, 5);
        assert_eq!(p.supply.food, 2);
        collect_round(&set, &mut p, 6);
        assert_eq!(p.supply.food, 3);
        collect_round(&set, &mut p, 7);
        assert_eq!(p.supply.food, 4);
        collect_round(&set, &mut p, 8);
        assert_eq!(p.supply.stone, 1, "the stone pays at round 8 start");
        assert!(p.round_space_deliveries.is_empty());
    }

    /// `B046-late`: played in round 12 only rounds 13 and 14 still exist, so
    /// exactly those two get the printed first two food placements and the
    /// stone (round 17) is dropped. Played in the last round nothing is
    /// marked at all.
    #[test]
    fn b046_late_marks_only_the_remaining_rounds() {
        let set = b046_set();

        let mut p = Player::new(0, 0);
        p.supply.clay = 2; // covers the printed 2-clay branch of the OR cost
        play_card_in_round(&set, &mut p, "B046", 12).unwrap();
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![13, 14], "rounds past 14 are discarded");
        assert_eq!(p.round_space_deliveries[&13][0].payload, food(1));
        assert_eq!(p.round_space_deliveries[&14][0].payload, food(1));
        collect_round(&set, &mut p, 13);
        collect_round(&set, &mut p, 14);
        assert_eq!(p.supply.food, 2);
        assert_eq!(p.supply.stone, 0, "the fifth placement fell past the board");
        assert!(p.round_space_deliveries.is_empty());

        // Played in the last round there is no upcoming round space at all:
        // the play resolves but marks nothing.
        let mut p14 = Player::new(0, 0);
        p14.supply.wood = 3;
        play_card_in_round(&set, &mut p14, "B046", 14).unwrap();
        assert!(p14.round_space_deliveries.is_empty());
    }

    /// The printed cost "3 木/2 レンガ" is an OR choice: the card is playable
    /// with either whole branch, never with a mix, and the engine's explicit
    /// choice pays exactly the selected branch.
    #[test]
    fn b046_alternative_cost_is_3_wood_or_2_clay() {
        let set = b046_set();
        let card = set.definition("B046").expect("B046 in the band-A pool");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "no resources at all");
        p.supply.wood = 2;
        p.supply.clay = 1;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "2 wood + 1 clay covers neither branch"
        );
        p.supply.wood = 3;
        p.supply.clay = 0;
        assert!(can_play(&set, card, &p, 1, 0), "3 wood pays option 0");
        p.supply.wood = 0;
        p.supply.clay = 2;
        assert!(can_play(&set, card, &p, 1, 0), "2 clay pays option 1");

        // The engine's choice validates and pays one whole branch.
        p.supply.wood = 3;
        p.supply.clay = 2;
        validate_minor_choice(card, &p, 0).expect("option 0 = 3 wood");
        validate_minor_choice(card, &p, 1).expect("option 1 = 2 clay");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay 2 clay");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 3, "the clay branch never touches the wood");
    }
}
