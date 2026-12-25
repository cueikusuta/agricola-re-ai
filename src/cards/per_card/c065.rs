// C065 穀物倉庫 (Granary) - per-card definition.
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source): ラウンド8、10、12のうち開始前のラウンドスペースに小麦1ずつ置く。これらの
// ラウンドのはじめに、その小麦を得る。 ("Place 1 grain on each of the not-yet-started
// round spaces among rounds 8, 10 and 12; gain that grain at the start of each of
// those rounds.")
//
// Cost: the ledger's printed OR choice 「3 木/3 レンガ」 (3 wood OR 3 clay). As in
// B046 (`OnPlayPayAlternativeCost`, A004 pattern), `cost` stays empty and the
// engine validates and pays exactly one whole branch. 0 prerequisites, 1 printed
// point (ledger points 1), `post_play.destination` is `played_area`.
//
// Effect: the existing `OnPlayPlaceOnRoundSpaces` with
// `RoundSpaceTargets::Absolute(vec![8, 10, 12])` resolves each absolute round
// through `RoundSpaceTargets::resolve`, which keeps only rounds strictly after the
// play round (and <= 14) -- exactly the printed 「開始前の」 restriction (same
// mechanism as B078's 5/8/10/12). One grain payload is repeated per surviving
// target; `from_supply: false` keeps the placed grain new material. The round-start
// collection is `StartRoundCollectOwnRoundSpace`.
//
// Sources: data/bga-card-specs/C065.json (play.cost_expr one_of 3 wood / 3 clay,
// effect place_on_round_spaces fixed_remaining rounds [8, 10, 12]); printed card
// text as in the ledger. Test contract: data/bga-card-tests/C065.json
// (C065-normal / C065-late / C065-last).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload};

/// Returns the CardDefinition for C065 穀物倉庫 (Granary).
///
/// Minor improvement, 1 printed point, no prerequisites. The printed OR cost
/// 「3 木/3 レンガ」 rides `OnPlayPayAlternativeCost`. On play, place 1 grain on
/// each of the not-yet-started rounds 8, 10 and 12 (absolute targets, dropped when
/// already past); each grain is collected at the start of its round.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C065".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Wood, 3)], vec![(Good::Clay, 3)]],
            },
            CardEffect::OnPlayPlaceOnRoundSpaces {
                targets: RoundSpaceTargets::Absolute(vec![8, 10, 12]),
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
        all_per_card_definitions, apply_minor_choice, can_play, card_set_for_game,
        validate_minor_choice, verified_band_c_cards, CardEffect, CardKind, CardSet, CardState,
        PostPlayDestination, RoundSpaceTargets,
    };
    use crate::model::{Good, Player, RoundSpacePayload};
    use crate::registry::{build_default_registry, EventKind};

    use super::card_definition;

    const ID: &str = "C065";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C065.json"
    ));

    /// The shared band-C pool: build.rs auto-collection wires every per-card file
    /// into `all_per_card_definitions()`, which `verified_band_c_cards` appends
    /// (band A deliberately drops `C`-prefixed ids, as for C060/C069).
    fn c065_set() -> CardSet {
        CardSet {
            definitions: verified_band_c_cards(),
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

    /// Definition parity with the printed card and the spec/test contract:
    /// minor improvement, OR cost 3 wood / 3 clay, 1 printed point, no
    /// prerequisite, one grain on the absolute round spaces 8/10/12, round-start
    /// collection, and played_area post-play destination.
    #[test]
    fn c065_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C065 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "C065-normal");
        assert_eq!(contract["cases"][1]["id"], "C065-late");
        assert_eq!(contract["cases"][2]["id"], "C065-last");

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty(), "the OR cost rides the alternative-cost effect");
        assert_eq!(card.points, 1);
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 3)], vec![(Good::Clay, 3)]],
                },
                CardEffect::OnPlayPlaceOnRoundSpaces {
                    targets: RoundSpaceTargets::Absolute(vec![8, 10, 12]),
                    action: None,
                    from_supply: false,
                    payloads: vec![grain(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, joins the band-C pool and every player-count
    /// deal, and the default registry indexes its play and round-start events.
    #[test]
    fn c065_is_collected_by_the_generated_per_card_registration() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_c_cards().iter().any(|card| card.id == ID),
            "C065 must be collected into verified_band_c_cards"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "C065 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("C065 must be registered in the default registry");
        let card = registry
            .get_by_external(ID)
            .expect("C065 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
        assert!(registry
            .event_candidates(EventKind::CardPlayed)
            .contains(&card_id));
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card_id));
    }

    /// `C065-normal`: played in round 5, the card places 1 grain on the
    /// not-yet-started round spaces 8, 10 and 12 (nothing else), and each marker
    /// pays 1 grain to the owner at that round's start. The placed grain is new
    /// material, not paid from stock; only the printed 3-wood branch is paid.
    #[test]
    fn c065_normal_places_one_grain_on_rounds_8_10_12() {
        let set = c065_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        play_card_in_round(&set, &mut p, ID, 5).unwrap();

        assert_eq!(p.supply.grain, 0, "placed grain is not paid from stock");
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(marked, vec![8, 10, 12]);
        for round in [8_u8, 10, 12] {
            assert_eq!(p.round_space_deliveries[&round][0].payload, grain(1));
        }

        for round in 1..=12 {
            let before = p.supply.grain;
            collect_round(&set, &mut p, round);
            assert_eq!(
                p.supply.grain,
                before + u32::from(matches!(round, 8 | 10 | 12)),
                "round {round} start pays only its own marker"
            );
        }
        assert_eq!(p.supply.grain, 3, "three marked rounds pay 1 grain each");
        assert!(p.round_space_deliveries.is_empty());
    }

    /// `C065-late`: round 8 has already started when the card is played in round
    /// 9, so only rounds 10 and 12 are marked.
    #[test]
    fn c065_late_play_marks_only_unstarted_rounds() {
        let set = c065_set();
        let mut p = Player::new(0, 0);
        p.supply.clay = 3;
        play_card_in_round(&set, &mut p, ID, 9).unwrap();
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![10, 12],
            "round 8 is already past"
        );
        collect_round(&set, &mut p, 10);
        assert_eq!(p.supply.grain, 1);
        collect_round(&set, &mut p, 12);
        assert_eq!(p.supply.grain, 2);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// `C065-last`: played in round 11, only round 12 remains unstarted.
    #[test]
    fn c065_last_play_marks_only_round_12() {
        let set = c065_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        play_card_in_round(&set, &mut p, ID, 11).unwrap();
        assert_eq!(
            p.round_space_deliveries.keys().copied().collect::<Vec<_>>(),
            vec![12]
        );
        collect_round(&set, &mut p, 12);
        assert_eq!(p.supply.grain, 1);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// Played in round 12 or later, no printed round remains unstarted: the card
    /// is still playable but marks nothing.
    #[test]
    fn c065_play_in_round_12_marks_nothing() {
        let set = c065_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 3;
        play_card_in_round(&set, &mut p, ID, 12).unwrap();
        assert!(p.round_space_deliveries.is_empty());
        collect_round(&set, &mut p, 13);
        collect_round(&set, &mut p, 14);
        assert_eq!(p.supply.grain, 0);
    }

    /// The printed cost 「3 木/3 レンガ」 is an OR choice: the card is playable with
    /// either whole branch, never with a mix, and the explicit choice pays exactly
    /// the selected branch.
    #[test]
    fn c065_alternative_cost_is_3_wood_or_3_clay() {
        let set = c065_set();
        let card = set.definition(ID).expect("C065 in the band-C pool");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "no resources at all");
        p.supply.wood = 2;
        p.supply.clay = 2;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "2 wood + 2 clay covers neither branch"
        );
        p.supply.wood = 3;
        p.supply.clay = 0;
        assert!(can_play(&set, card, &p, 1, 0), "3 wood pays option 0");
        p.supply.wood = 0;
        p.supply.clay = 3;
        assert!(can_play(&set, card, &p, 1, 0), "3 clay pays option 1");

        p.supply.wood = 3;
        p.supply.clay = 3;
        validate_minor_choice(card, &p, 0).expect("option 0 = 3 wood");
        validate_minor_choice(card, &p, 1).expect("option 1 = 3 clay");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay 3 clay");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 3, "the clay branch never touches the wood");
    }
}
