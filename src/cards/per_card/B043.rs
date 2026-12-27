// B043 料理店 (Chophouse) - per-card definition (Issue #3109, wave 2).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, RoundSpaceTargets};
use crate::model::{Good, RoundSpacePayload, Space};

/// Returns the CardDefinition for B043 料理店 (Chophouse).
///
/// Minor improvement, 1 printed point, no prerequisites. The printed play cost
/// is the OR-choice "2 木/2 レンガ" (ledger `card_text`'s cost column and the
/// spec's `alternative_cost_notes`): `cost` stays empty and the choice rides
/// `OnPlayPayAlternativeCost` (A004 幅木 pattern — the engine validates and
/// pays exactly one whole branch).
///
/// Ledger `card_text` (authoritative transcription, summarised in our own
/// words): every time the owner uses the 「小麦の種/野菜の種」 seed action
/// space, put 1 food on each of the next 3/2 round spaces, and the owner takes
/// those foods at the start of each of those rounds. The slash notation is
/// positional: Grain Seeds marks the next three round spaces, Vegetable Seeds
/// the next two (Lookout Appendix p.4 slash ruling, recorded in
/// `docs/rule-decisions.md` together with the Unofficial Compendium v4.1
/// cross-check). Both halves ride the existing
/// `AfterWorkerSpacePlaceOnRoundSpaces` vocabulary with offsets 1-3 / 1-2, and
/// the collection at each round start is `StartRoundCollectOwnRoundSpace`.
/// Rounds past the last one (14) are dropped by the schedule helper, so a late
/// seed-space use simply marks fewer rounds.
///
/// Registration: build.rs collects this file into `all_per_card_definitions()`,
/// which `verified_band_a_cards` appends (the shared per-card route, band
/// letter notwithstanding), so the default registry deals B043 exactly once.
/// The band-B pool no longer defines it (this file replaces that literal).
/// Spec: data/bga-card-specs/B043.json. Test contract:
/// data/bga-card-tests/B043.json (B043-normal / B043-not-triggered).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B043".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Wood, 2)], vec![(Good::Clay, 2)]],
            },
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::GrainSeeds],
                targets: RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                payloads: vec![food(1)],
            },
            CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                spaces: vec![Space::VegetableSeeds],
                targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                payloads: vec![food(1)],
            },
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn food(amount: u32) -> RoundSpacePayload {
    RoundSpacePayload::Good {
        good: Good::Food,
        amount,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::{dispatch_after_worker, dispatch_play, dispatch_start_round};
    use crate::cards::{
        all_per_card_definitions, apply_minor_choice, can_play, card_set_for_game,
        validate_minor_choice, verified_band_a_cards, verified_band_b_cards, CardEffect, CardKind,
        CardSet, CardState, PostPlayDestination, RoundSpaceTargets,
    };
    use crate::model::{Good, Player, Space};

    use super::{card_definition, food};

    const ID: &str = "B043";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B043.json"
    ));

    /// The band-A pool: build.rs auto-collection wires every per-card file into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends (the
    /// registration route B014 鷹の塔 rides since Issue #2793), so every test
    /// below plays B043 from the pool its definition actually reaches.
    fn b043_set() -> CardSet {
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

    /// The production after-worker-space dispatch: the owner used `space` this
    /// turn, so every matching `AfterWorkerSpacePlaceOnRoundSpaces` takes
    /// effect.
    fn worker_after(set: &CardSet, player: &mut Player, space: Space, round: u8) {
        let mut cards = CardState::default();
        let mut players = vec![player.clone()];
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let mut accumulations = BTreeMap::new();
        let animal_accumulations = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well_food_schedule = BTreeMap::new();
        dispatch_after_worker(
            set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut improvement_market,
            &mut delayed_well,
            round,
            0,
            &used_spaces,
            &mut accumulations,
            &animal_accumulations,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
            &mut well_food_schedule,
        )
        .unwrap();
        *player = players.into_iter().next().unwrap();
    }

    /// The production round-start dispatch: the owner collects everything the
    /// card marked on this round's space.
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

    /// Definition parity with the printed card (ledger `card_text`, spec
    /// `identity`/`play`/`effects`): minor improvement, 1 printed point, no
    /// prerequisites, the printed OR cost "2 木/2 レンガ" as the A004-style
    /// alternative-cost choice, the Grain Seeds 3-round and Vegetable Seeds
    /// 2-round placements, and round-start collection.
    #[test]
    fn b043_definition_matches_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B043 contract JSON");
        let cases = contract["cases"].as_array().expect("contract cases");
        assert_eq!(cases.len(), 2, "contract carries the two print cases");
        assert_eq!(cases[0]["id"], "B043-normal");
        assert_eq!(cases[0]["action"]["use_space"], "grain_seeds");
        assert_eq!(cases[0]["expected"]["food_marked_on_rounds"], true);
        assert_eq!(cases[1]["id"], "B043-not-triggered");
        assert_eq!(cases[1]["action"]["use_space"], "farmland");
        assert_eq!(cases[1]["expected"]["food_marked_on_rounds"], false);

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.points, 1, "printed_points is 1");
        assert_eq!(
            card.cost,
            vec![],
            "the OR cost rides OnPlayPayAlternativeCost, not the base cost list"
        );
        assert!(
            card.use_limit.is_none(),
            "B043 prints no per-round use limit"
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "B043 prints no prerequisites"
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Wood, 2)], vec![(Good::Clay, 2)]],
                },
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![Space::GrainSeeds],
                    targets: RoundSpaceTargets::Offsets(vec![1, 2, 3]),
                    payloads: vec![food(1)],
                },
                CardEffect::AfterWorkerSpacePlaceOnRoundSpaces {
                    spaces: vec![Space::VegetableSeeds],
                    targets: RoundSpaceTargets::Offsets(vec![1, 2]),
                    payloads: vec![food(1)],
                },
                CardEffect::StartRoundCollectOwnRoundSpace,
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file's definition into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends, so
    /// B043 is dealt by the default registry exactly once. The band-B pool
    /// chains no per-card definitions and must no longer hold a second literal.
    #[test]
    fn b043_joins_the_band_a_per_card_route_and_not_band_b() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1, "exactly one per-card definition");
        assert_eq!(collected[0], card_definition());

        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B043 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == ID),
            "verified_band_b_cards no longer keeps a B043 literal"
        );

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("B043 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "the registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "B043 is dealt at {players} players"
            );
        }
    }

    /// `B043-normal`: using Grain Seeds marks the next 3 round spaces with
    /// 1 food each, collected at the start of each of those rounds. The
    /// unrelated-space half (`B043-not-triggered`) marks nothing.
    #[test]
    fn b043_grain_seeds_marks_next_three_round_spaces_and_collects() {
        let set = b043_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 2; // covers the printed 2-wood branch of the OR cost
        play_card_in_round(&set, &mut p, ID, 6).unwrap();

        // B043-not-triggered: Farmland is not a seed space, nothing is marked.
        worker_after(&set, &mut p, Space::Farmland, 6);
        assert!(p.round_space_deliveries.is_empty());

        // B043-normal: Grain Seeds in round 6 marks rounds 7, 8 and 9.
        worker_after(&set, &mut p, Space::GrainSeeds, 6);
        for round in [7_u8, 8, 9] {
            assert_eq!(
                p.round_space_deliveries.get(&round).map(Vec::len),
                Some(1),
                "round {round} must carry exactly one marking"
            );
            assert_eq!(p.round_space_deliveries[&round][0].payload, food(1));
        }
        assert_eq!(p.round_space_deliveries.get(&10), None, "only 3 rounds");

        // Each marking is collected at the start of its own round.
        collect_round(&set, &mut p, 7);
        assert_eq!(p.supply.food, 1);
        collect_round(&set, &mut p, 8);
        assert_eq!(p.supply.food, 2);
        collect_round(&set, &mut p, 9);
        assert_eq!(p.supply.food, 3);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// Vegetable Seeds marks only the next 2 round spaces (the second print
    /// line), independent of the Grain Seeds span.
    #[test]
    fn b043_vegetable_seeds_marks_next_two_round_spaces() {
        let set = b043_set();
        let mut p = Player::new(0, 0);
        p.supply.clay = 2; // covers the printed 2-clay branch of the OR cost
        play_card_in_round(&set, &mut p, ID, 5).unwrap();

        worker_after(&set, &mut p, Space::VegetableSeeds, 5);
        let marked: Vec<u8> = p.round_space_deliveries.keys().copied().collect();
        assert_eq!(
            marked,
            vec![6, 7],
            "Vegetable Seeds marks exactly the next 2 round spaces"
        );
        assert_eq!(p.round_space_deliveries[&6][0].payload, food(1));
        assert_eq!(p.round_space_deliveries[&7][0].payload, food(1));

        collect_round(&set, &mut p, 6);
        collect_round(&set, &mut p, 7);
        assert_eq!(p.supply.food, 2);
        assert!(p.round_space_deliveries.is_empty());
    }

    /// Late play: the schedule helper drops rounds past 14 without shifting the
    /// payloads, so a Grain Seeds use in round 13 marks only round 14 and a use
    /// in the last round marks nothing.
    #[test]
    fn b043_late_use_marks_only_the_remaining_rounds() {
        let set = b043_set();
        let mut p = Player::new(0, 0);
        p.supply.wood = 2;
        play_card_in_round(&set, &mut p, ID, 13).unwrap();

        worker_after(&set, &mut p, Space::GrainSeeds, 13);
        assert_eq!(p.round_space_deliveries.len(), 1);
        assert_eq!(p.round_space_deliveries.get(&14).map(Vec::len), Some(1));
        let food_before = p.supply.food;
        collect_round(&set, &mut p, 14);
        assert_eq!(
            p.supply.food,
            food_before + 1,
            "round 14 pays the only surviving marking"
        );
        assert!(p.round_space_deliveries.is_empty());

        worker_after(&set, &mut p, Space::GrainSeeds, 14);
        assert!(
            p.round_space_deliveries.is_empty(),
            "the last round has no upcoming round space"
        );
    }

    /// The printed cost "2 木/2 レンガ" is an OR choice: the card is playable
    /// with either whole branch, never with a mix, and the engine's explicit
    /// choice pays exactly the selected branch.
    #[test]
    fn b043_alternative_cost_is_2_wood_or_2_clay() {
        let set = b043_set();
        let card = set.definition(ID).expect("B043 in the band-A pool");
        let mut p = Player::new(0, 0);
        assert!(!can_play(&set, card, &p, 1, 0), "no resources at all");
        p.supply.wood = 1;
        p.supply.clay = 1;
        assert!(
            !can_play(&set, card, &p, 1, 0),
            "1 wood + 1 clay covers neither branch"
        );
        p.supply.wood = 2;
        p.supply.clay = 0;
        assert!(can_play(&set, card, &p, 1, 0), "2 wood pays option 0");
        p.supply.wood = 0;
        p.supply.clay = 2;
        assert!(can_play(&set, card, &p, 1, 0), "2 clay pays option 1");

        // The engine's choice validates and pays one whole branch.
        p.supply.wood = 2;
        p.supply.clay = 2;
        validate_minor_choice(card, &p, 0).expect("option 0 = 2 wood");
        validate_minor_choice(card, &p, 1).expect("option 1 = 2 clay");
        apply_minor_choice(&set.definitions, card, &mut p, 1).expect("pay 2 clay");
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.wood, 2, "the clay branch never touches the wood");
    }
}
