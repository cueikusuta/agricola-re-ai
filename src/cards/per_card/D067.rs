// D067 刈り取りフック (Reap Hook) - per-card definition (Issue #3149).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   「ラウンド4、7、9、11、13、14のうち、以降の近い3ラウンドのスペースに小麦1を置く。
//     これらのラウンドのはじめに、その小麦を得る。」
// Place 1 grain on each of the next three round spaces among rounds 4, 7, 9,
// 11, 13 and 14 that have not started yet; at the start of each of those
// rounds, take that grain.
//
// Cost: 1 wood (ledger cost `wood:1`), no prerequisite (ledger prerequisite
// `none`), 0 printed points. `post_play.destination` is `played_area`
// (Issue #715: only the per-deck cards 001-009 pass left).
//
// The whole effect uses existing vocabulary, so no new CardEffect variant or
// engine change is needed: `OnPlayPlaceOnRoundSpaces` with
// `RoundSpaceTargets::NextNFromSet { rounds: [4, 7, 9, 11, 13, 14], count: 3 }`
// resolves to the first three listed rounds strictly after the play round
// (rounds past 14 or already started are never selected), and one grain is
// placed on each of them. `StartRoundCollectOwnRoundSpace` pays each marker
// to the owner at that round's start, exactly like B078's reed markers.
// `from_supply: false` keeps the placed grain new material (the card asks to
// place grain, not to pay grain from stock).
// Spec: data/bga-card-specs/D067.json; contract cases:
// data/bga-card-tests/D067.json (`D067-cost-prereq`).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for D067 刈り取りフック (Reap Hook).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D067".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::NextNFromSet {
                    rounds: vec![4, 7, 9, 11, 13, 14],
                    count: 3,
                },
                action: None,
                from_supply: false,
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Grain,
                    amount: 1,
                }],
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
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards, CardEffect,
        CardKind, CardSet, CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::model::{Good, Player, RoundSpacePayload};
    use crate::registry::{build_default_registry, EventKind};

    use super::card_definition;

    const ID: &str = "D067";

    /// The shared band-A pool: build.rs auto-collection wires every per-card
    /// file into `all_per_card_definitions()`, which `verified_band_a_cards`
    /// appends, so the tests below play D067 from the pool it is dealt from.
    fn d067_set() -> CardSet {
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

    fn grain(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Grain,
            amount,
        }
    }

    fn marked_rounds(player: &Player) -> Vec<u8> {
        player.round_space_deliveries.keys().copied().collect()
    }

    /// Definition parity with the printed card: minor improvement, 1 wood
    /// cost, 0 printed points, no prerequisite, one grain on the next three
    /// of rounds 4/7/9/11/13/14, round-start collection, played_area.
    #[test]
    fn d067_definition_matches_the_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::NextNFromSet {
                        rounds: vec![4, 7, 9, 11, 13, 14],
                        count: 3,
                    },
                    action: None,
                    from_supply: false,
                    payloads: vec![grain(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, `verified_band_a_cards` appends it, and
    /// the default registry indexes both its play and round-start events.
    #[test]
    fn d067_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "D067 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "D067 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("D067 must be registered in the default registry");
        let card = registry
            .get_by_external(ID)
            .expect("D067 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
        assert!(registry
            .event_candidates(EventKind::CardPlayed)
            .contains(&card_id));
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card_id));
    }

    /// Played in round 1: the next three listed rounds are 4, 7 and 9. Each
    /// marker pays one grain at its round's start; rounds 11, 13 and 14 get
    /// nothing, and no grain is paid from stock.
    #[test]
    fn d067_played_in_round_1_marks_rounds_4_7_9() {
        let set = d067_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, ID, 1).unwrap();

        assert_eq!(p.supply.wood, 0, "the printed 1 wood cost is paid");
        assert_eq!(p.supply.grain, 0, "placed grain is not paid from stock");
        assert_eq!(marked_rounds(&p), vec![4, 7, 9]);
        for round in [4_u8, 7, 9] {
            assert_eq!(p.round_space_deliveries[&round][0].payload, grain(1));
        }

        for round in 1..=14 {
            let before = p.supply.grain;
            collect_round(&set, &mut p, round);
            assert_eq!(
                p.supply.grain,
                before + u32::from(matches!(round, 4 | 7 | 9)),
                "round {round} start pays only its own marker"
            );
        }
        assert_eq!(p.supply.grain, 3, "three marked rounds pay 1 grain each");
        assert!(p.round_space_deliveries.is_empty());
    }

    /// Played in round 8: rounds 4 and 7 have already started, so the next
    /// three listed rounds are 9, 11 and 13 (round 14 is the fourth).
    #[test]
    fn d067_played_in_round_8_marks_the_next_three_listed_rounds() {
        let set = d067_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, ID, 8).unwrap();
        assert_eq!(marked_rounds(&p), vec![9, 11, 13]);
        collect_round(&set, &mut p, 9);
        collect_round(&set, &mut p, 11);
        collect_round(&set, &mut p, 13);
        collect_round(&set, &mut p, 14);
        assert_eq!(p.supply.grain, 3);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// Played in round 4 itself: round 4 has already begun, so the next
    /// three listed rounds are 7, 9 and 11.
    #[test]
    fn d067_played_in_round_4_excludes_the_current_round() {
        let set = d067_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, ID, 4).unwrap();
        assert_eq!(marked_rounds(&p), vec![7, 9, 11]);
    }

    /// Played in round 10: only 11, 13 and 14 remain among the listed rounds.
    #[test]
    fn d067_played_in_round_10_marks_11_13_14() {
        let set = d067_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, ID, 10).unwrap();
        assert_eq!(marked_rounds(&p), vec![11, 13, 14]);
    }

    /// Played in round 12: only 13 and 14 remain, so two markers are placed
    /// (no third round exists to fill the set).
    #[test]
    fn d067_played_in_round_12_marks_only_the_two_remaining_rounds() {
        let set = d067_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, ID, 12).unwrap();
        assert_eq!(marked_rounds(&p), vec![13, 14]);
        collect_round(&set, &mut p, 13);
        collect_round(&set, &mut p, 14);
        assert_eq!(p.supply.grain, 2);
    }

    /// Played in round 14: no future round remains, so nothing is placed.
    #[test]
    fn d067_played_in_round_14_places_nothing() {
        let set = d067_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;
        play_card_in_round(&set, &mut p, ID, 14).unwrap();
        assert!(p.round_space_deliveries.is_empty());
        assert_eq!(p.supply.grain, 0);
    }

    /// The printed cost is 1 wood: without wood the card cannot be played,
    /// and other resources never substitute for it.
    #[test]
    fn d067_requires_one_wood() {
        let set = d067_set();
        let card = set.definition(ID).expect("D067 in the band-A pool");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "0 wood cannot pay");
        assert!(
            play_card_in_round(&set, &mut p, ID, 1).is_err(),
            "the harness refuses the illegal play"
        );
        assert!(p.round_space_deliveries.is_empty());

        p.supply.clay = 9;
        p.supply.reed = 9;
        p.supply.stone = 9;
        p.supply.grain = 9;
        p.supply.food = 9;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "other goods never substitute for wood"
        );

        p.supply.wood = 1;
        assert!(can_play(&set, card, &p, 1, 0), "1 wood pays the cost");
    }
}
