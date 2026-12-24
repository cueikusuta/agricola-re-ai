// B078 葦の群生帯 (Reed Belt) - per-card definition (Issue #3112, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source): 開始前のラウンドスペース5、8、10、12に葦1ずつ置く。各ラウンドのはじめに
// その葦を得る。 ("Place 1 reed on each of the not-yet-started round spaces
// 5, 8, 10 and 12; gain that reed at the start of each round.")
//
// Cost: food 2 (ledger cost `food:2`, spec play.cost), no prerequisite
// (ledger prerequisite `none`, spec prerequisites []), 0 printed points.
// `post_play.destination` is `played_area` (Issue #715: only the per-deck
// cards 001-009 pass left, so this card stays in front of its owner).
//
// The whole effect uses existing vocabulary, so no new CardEffect variant or
// dispatcher change is needed: `OnPlayPlaceOnRoundSpaces` with
// `RoundSpaceTargets::Absolute(vec![5, 8, 10, 12])` resolves each absolute
// round through `RoundSpaceTargets::resolve`, which keeps only rounds strictly
// after the play round (and <= 14), exactly the printed "開始前の" restriction.
// One reed payload is repeated on every surviving target, and
// `StartRoundCollectOwnRoundSpace` pays each marker to the owner at that
// round's start. `from_supply: false` keeps the placed reed new material
// (the card asks to place reeds, not to pay reeds from stock).
// Spec: data/bga-card-specs/B078.json (`gain_resource` with
// `schedule: reed 1 rounds [5, 8, 10, 12]`, `bga_checked`, no unresolved
// fields). Test contract: data/bga-card-tests/B078.json (B078-normal /
// B078-late-play).
//
// Registered through build.rs's per-card collector: `verified_band_a_cards`
// appends `all_per_card_definitions()`, so B078 joins the default registry
// pool without touching any band file.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for B078 葦の群生帯 (Reed Belt).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B078".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Absolute(vec![5, 8, 10, 12]),
                action: None,
                from_supply: false,
                payloads: vec![RoundSpacePayload::Good {
                    good: Good::Reed,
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

    const ID: &str = "B078";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B078.json"
    ));

    /// The shared band-A pool: build.rs auto-collection wires every per-card
    /// file into `all_per_card_definitions()`, which `verified_band_a_cards`
    /// appends, so every test below plays B078 from the pool it is dealt from.
    fn b078_set() -> CardSet {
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

    fn reed(amount: u32) -> RoundSpacePayload {
        RoundSpacePayload::Good {
            good: Good::Reed,
            amount,
        }
    }

    /// Definition parity with the printed card and the spec/test contract:
    /// minor improvement, 2 food cost, 0 printed points, no prerequisite,
    /// one reed on the absolute round spaces 5/8/10/12, round-start
    /// collection, and played_area post-play destination.
    #[test]
    fn b078_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B078 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B078-normal");
        assert_eq!(contract["cases"][1]["id"], "B078-late-play");

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 2)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Absolute(vec![5, 8, 10, 12]),
                    action: None,
                    from_supply: false,
                    payloads: vec![reed(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B078 is dealt in registry games (no band file edit needed), and the
    /// default registry indexes both its play and round-start events.
    #[test]
    fn b078_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B078 must be collected into verified_band_a_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true)
                    .definition(ID)
                    .is_some(),
                "B078 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("B078 must be registered in the default registry");
        let card = registry
            .get_by_external(ID)
            .expect("B078 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
        assert!(registry
            .event_candidates(EventKind::CardPlayed)
            .contains(&card_id));
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card_id));
    }

    /// `B078-normal`: played in round 1, the card places 1 reed on the
    /// not-yet-started round spaces 5, 8, 10 and 12 (no reed on any other
    /// round), and each marker pays 1 reed to the owner at that round's start.
    /// The placed reeds are new material, not paid from stock; only the
    /// printed 2 food cost is paid.
    #[test]
    fn b078_normal_places_one_reed_on_rounds_5_8_10_12() {
        let set = b078_set();
        let mut p = Player::new(0, 0);
        p.supply.food = 2;
        play_card_in_round(&set, &mut p, ID, 1).unwrap();

        assert_eq!(p.supply.food, 0, "the printed 2 food cost is paid");
        assert_eq!(p.supply.reed, 0, "placed reeds are not paid from stock");
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![5, 8, 10, 12]);
        for round in [5_u8, 8, 10, 12] {
            assert_eq!(p.round_space_deliveries[&round][0].payload, reed(1));
        }

        for round in 1..=12 {
            let before = p.supply.reed;
            collect_round(&set, &mut p, round);
            assert_eq!(
                p.supply.reed,
                before + u32::from(matches!(round, 5 | 8 | 10 | 12)),
                "round {round} start pays only its own marker"
            );
        }
        assert_eq!(p.supply.reed, 4, "four marked rounds pay 1 reed each");
        assert!(p.round_space_deliveries.is_empty());
    }

    /// `B078-late-play`: only the numbered rounds strictly after the play
    /// round receive a reed. Played in round 5 -> 8/10/12; played in round 9
    /// -> 10/12; played in round 12 (or later) -> nothing, because round 12
    /// has already begun.
    #[test]
    fn b078_late_play_marks_only_future_rounds() {
        let set = b078_set();

        let mut p5 = Player::new(0, 0);
        p5.supply.food = 2;
        play_card_in_round(&set, &mut p5, ID, 5).unwrap();
        assert_eq!(
            p5.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![8, 10, 12],
            "round 5 itself has already started"
        );
        collect_round(&set, &mut p5, 8);
        collect_round(&set, &mut p5, 10);
        collect_round(&set, &mut p5, 12);
        assert_eq!(p5.supply.reed, 3);

        let mut p9 = Player::new(0, 0);
        p9.supply.food = 2;
        play_card_in_round(&set, &mut p9, ID, 9).unwrap();
        assert_eq!(
            p9.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![10, 12],
            "rounds 5 and 8 are already past"
        );
        collect_round(&set, &mut p9, 10);
        assert_eq!(p9.supply.reed, 1);
        collect_round(&set, &mut p9, 12);
        assert_eq!(p9.supply.reed, 2);
        assert!(p9.round_space_deliveries.is_empty());

        let mut p12 = Player::new(0, 0);
        p12.supply.food = 2;
        play_card_in_round(&set, &mut p12, ID, 12).unwrap();
        assert!(
            p12.round_space_deliveries.is_empty(),
            "no still-unstarted printed round remains"
        );
        collect_round(&set, &mut p12, 12);
        collect_round(&set, &mut p12, 13);
        collect_round(&set, &mut p12, 14);
        assert_eq!(p12.supply.reed, 0);
    }

    /// The printed cost is 2 food: a player with 0 or 1 food cannot play
    /// B078, and other resources never substitute for the food.
    #[test]
    fn b078_requires_two_food() {
        let set = b078_set();
        let card = set.definition(ID).expect("B078 in the band-A pool");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "0 food cannot pay");
        assert!(
            play_card_in_round(&set, &mut p, ID, 1).is_err(),
            "the harness refuses the illegal play"
        );
        assert!(p.round_space_deliveries.is_empty());

        p.supply.food = 1;
        assert!(!can_play(&set, card, &p, 1, 0), "1 food cannot pay");
        p.supply.wood = 99;
        p.supply.clay = 99;
        p.supply.reed = 99;
        p.supply.stone = 99;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "building resources never substitute for food"
        );

        p.supply.food = 2;
        assert!(can_play(&set, card, &p, 1, 0), "2 food pays the cost");
    }
}
