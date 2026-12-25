// B074 深い森 (Thick Forest) - per-card definition (Issue #3015).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination, RoundSpaceTargets,
};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B074 深い森 (Thick Forest).
///
/// Minor improvement, no goods cost, 0 printed points, printed prerequisite
/// 「手元にレンガ5以上」 (at least 5 clay in hand). Printed text (ledger
/// `card_text`, the authoritative source): まだ始まっていないラウンドのうち、
/// 偶数のラウンドのスペースに木材を1つずつ置く。これらのラウンドのはじめに
/// その木材を得る。 On play, place 1 wood on each still-unstarted even round's
/// space and collect it at the start of that round.
///
/// The whole effect rides existing vocabulary, so no dedicated variant or
/// dispatcher change is needed: `Prerequisite(ResourceAtLeast { Clay, 5 })`
/// guards the play (the same play-time, pre-cost resource minimum C081 uses),
/// `OnPlayPlaceOnRoundSpaces` with `RoundSpaceTargets::RemainingEven` places
/// one wood marker per remaining even round (`r > current && r <= 14 &&
/// r % 2 == 0` — the round in progress has already started, so it never
/// receives wood), and `StartRoundCollectOwnRoundSpace` pays each marker to
/// the owner at that round's start. `from_supply: false` keeps the placed wood
/// new material (the card asks to place wood, not to pay wood).
/// Spec: data/bga-card-specs/B074.json (`gain_resource` with
/// `schedule: wood 1 rounds even_unstarted`). Test contract:
/// data/bga-card-tests/B074.json (B074-normal / B074-prereq-fail).
///
/// Registered through the build.rs per-card collector: `verified_band_a_cards`
/// appends `all_per_card_definitions()`, so B074 joins the default registry
/// pool (the shared route every per-card file rides).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B074".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::ResourceAtLeast {
                    good: Good::Clay,
                    number: 5,
                },
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::RemainingEven,
                action: None,
                from_supply: false,
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Wood,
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
        can_play, verified_band_a_cards, verified_band_b_cards, CardEffect, CardKind, CardSet,
        CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::model::{Good, Player, RoundSpacePayload};

    use super::card_definition;

    /// The band-A pool: build.rs auto-collection wires every per-card file
    /// into `all_per_card_definitions()`, which `verified_band_a_cards`
    /// appends, so every test below plays B074 from the pool it will be dealt
    /// from (and the definition lookup fails loudly if the wiring regresses).
    fn b074_set() -> CardSet {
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

    fn wood(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Wood,
            amount,
        }
    }

    /// Definition parity with the printed card (ledger card_text and spec
    /// `identity`/`play`/`effects`): minor improvement, 0 printed points, no
    /// goods cost, the 「手元にレンガ5以上」 clay-5 prerequisite, one wood
    /// marker per remaining even round, and round-start collection.
    #[test]
    fn b074_definition_matches_printed_card() {
        let card = card_definition();
        assert_eq!(card.id, "B074");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 0, "printed_points is 0");
        assert_eq!(card.cost, vec![], "the card prints no goods cost");
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: crate::cards::CardRequirement::ResourceAtLeast {
                        good: Good::Clay,
                        number: 5,
                    },
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::RemainingEven,
                    action: None,
                    from_supply: false,
                    payloads: vec![wood(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file's definition into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B074 is dealt in registry games (the shared route for every per-card
    /// file, band letter notwithstanding — B046 rides the same pool). The
    /// band-B pool chains no per-card definitions, so B074 must not appear
    /// there.
    #[test]
    fn b074_joins_the_band_a_per_card_route_and_not_band_b() {
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == "B074"),
            "B074 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == "B074"),
            "verified_band_b_cards chains no per-card definitions"
        );
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == "B046"),
            "the shared chain keeps the existing per-card definitions"
        );
    }

    /// `B074-normal`: played in round 1 the card marks every still-unstarted
    /// even round (2..=14) with 1 wood, and each marking pays exactly 1 wood
    /// at the start of its own round (spec expected: wood_gained_round_2/4/6
    /// = 1). The markers are new material: the owner's wood stock does not
    /// drop when they are placed.
    #[test]
    fn b074_normal_places_wood_on_remaining_even_rounds() {
        let set = b074_set();
        let mut p = Player::new(0, 0);
        p.supply.clay = 5; // covers the printed clay-5 prerequisite
        play_card_in_round(&set, &mut p, "B074", 1).unwrap();

        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(
            marked,
            vec![2, 4, 6, 8, 10, 12, 14],
            "every unstarted even round carries exactly one marker"
        );
        for round in [2_u8, 4, 6, 8, 10, 12, 14] {
            assert_eq!(
                p.round_space_deliveries[&round][0].payload,
                wood(1),
                "round {round} carries 1 wood"
            );
        }
        assert_eq!(
            p.supply.wood, 0,
            "the placed wood is new material, not paid from stock"
        );

        // Each marking is collected at the start of its own round.
        collect_round(&set, &mut p, 2);
        assert_eq!(p.supply.wood, 1, "round 2 start pays 1 wood");
        collect_round(&set, &mut p, 3);
        assert_eq!(p.supply.wood, 1, "odd rounds pay nothing");
        collect_round(&set, &mut p, 4);
        assert_eq!(p.supply.wood, 2, "round 4 start pays 1 wood");
        collect_round(&set, &mut p, 6);
        assert_eq!(p.supply.wood, 3, "round 6 start pays 1 wood");
        collect_round(&set, &mut p, 8);
        collect_round(&set, &mut p, 10);
        collect_round(&set, &mut p, 12);
        collect_round(&set, &mut p, 14);
        assert_eq!(
            p.supply.wood, 7,
            "seven even rounds pay one wood each in total"
        );
        assert!(p.round_space_deliveries.is_empty());
    }

    /// `B074-prereq-fail`: with fewer than 5 clay in hand the play is illegal
    /// (can_play rejects it before any marker is placed); with 5 clay it is
    /// legal. Other resources never substitute for the clay.
    #[test]
    fn b074_prereq_requires_five_clay() {
        let set = b074_set();
        let card = set.definition("B074").expect("B074 in the band-A pool");

        let mut p = Player::new(0, 0);
        p.supply.clay = 4;
        assert!(!can_play(&set, card, &p, 1, 0), "4 clay is not enough");
        assert!(
            play_card_in_round(&set, &mut p, "B074", 1).is_err(),
            "the harness must refuse the illegal play"
        );
        assert!(
            p.round_space_deliveries.is_empty(),
            "a rejected play places nothing"
        );

        p.supply.wood = 99;
        p.supply.stone = 99;
        p.supply.reed = 99;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "other building resources never substitute for the clay"
        );

        p.supply.clay = 5;
        assert!(can_play(&set, card, &p, 1, 0), "5 clay is enough");
        let mut p6 = Player::new(0, 0);
        p6.supply.clay = 6;
        assert!(can_play(&set, card, &p6, 1, 0), "6 clay is enough");
    }

    /// A late play marks only the even rounds that have not started yet:
    /// played in round 7 the markers ride rounds 8/10/12/14, played in round
    /// 14 no round is left and the play resolves while marking nothing.
    #[test]
    fn b074_late_play_marks_only_remaining_even_rounds() {
        let set = b074_set();

        let mut p = Player::new(0, 0);
        p.supply.clay = 5;
        play_card_in_round(&set, &mut p, "B074", 7).unwrap();
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![8, 10, 12, 14], "only future even rounds");
        collect_round(&set, &mut p, 8);
        collect_round(&set, &mut p, 10);
        collect_round(&set, &mut p, 12);
        collect_round(&set, &mut p, 14);
        assert_eq!(p.supply.wood, 4);
        assert!(p.round_space_deliveries.is_empty());

        let mut p13 = Player::new(0, 0);
        p13.supply.clay = 5;
        play_card_in_round(&set, &mut p13, "B074", 13).unwrap();
        let marked: Vec<u8> = p13.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![14], "round 14 is the last even round");
        collect_round(&set, &mut p13, 14);
        assert_eq!(p13.supply.wood, 1);

        // Played in the last round there is no unstarted round at all: the
        // play resolves but marks nothing.
        let mut p14 = Player::new(0, 0);
        p14.supply.clay = 5;
        play_card_in_round(&set, &mut p14, "B074", 14).unwrap();
        assert!(p14.round_space_deliveries.is_empty());
        assert_eq!(p14.supply.wood, 0);
    }
}
