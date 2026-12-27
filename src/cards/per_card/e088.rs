// E088 柵作りの達人 (Master Fencer) - per-card definition (Issue #3447).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv row E088 `card_text`, the
// authoritative transcription the Issue names): 「石の家に住み次第、各
// ラウンドのはじめに木2か3を支払うことで、それぞれ柵を3本か4本建設する
// ことができる。」 Once living in a stone house, at the start of each
// round you may pay 2 or 3 wood to build 3 or 4 fences respectively.
//
// Identity (ledger row + data/bga-card-specs/E088.json): occupation, no
// play cost, no prerequisite (it may be played before renovating to
// stone), 0 printed points, `post_play = played_area`.
//
// Vocabulary: there was no existing `CardEffect` combining the
// stone-house gate, the round-start trigger, the mutually exclusive
// wood-for-fences payment tiers and real fence placement
// (`StartRoundBuildStableIfStoneHouse` builds a stable and has no
// choice; `OnPlayBuildFences` fires only on play), so this card uses
// the dedicated tail variant `StartRoundBuildFencesIfStoneHouse`
// carrying the printed `(wood_cost, fences_built)` tiers. Issue #3447
// allows the minimal wiring this needs. Live rounds offer legal tiers through the
// opening queue. Recorded plans and live choices use the same atomic
// pasture builder. The payment arithmetic itself is pinned
// through `e_action_and_build_ops::apply_fence_master_round_start`.
//
// Sources: the ledger `card_text` transcription; data/bga-card-specs/
// E088.json `bga.references` — third-party BGA wiki (checked
// 2026-11-20). No Lookout ruling was needed: the printed text, the
// spec and the test contract agree on trigger, gate and tiers.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E088 柵作りの達人.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E088".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::StartRoundBuildFencesIfStoneHouse {
            options: vec![(2, 3), (3, 4)],
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_events::dispatch_start_round;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, CardEffect, CardKind, CardSet,
        CardState, PostPlayDestination,
    };
    use crate::e_action_and_build_ops::{apply_fence_master_round_start, FenceMasterChoice};
    use crate::engine::action_grant_tests::draft;
    use crate::engine::{Action, Detail};
    use crate::future_delivery_ops::RoundStartPlanChoice;
    use crate::model::{House, Player, Space, Supply};
    use std::collections::{BTreeMap, BTreeSet};

    const CARD: &str = "E088";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E088.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E088.json"
    ));

    /// The two printed tiers, in printed order: `(wood_cost, fences)`.
    fn printed_options() -> Vec<(u32, u32)> {
        vec![(2, 3), (3, 4)]
    }

    fn owner(house: House, wood: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(CARD.to_owned());
        player.house = house;
        player.supply.wood = wood;
        player
    }

    /// Fixture surgery (B015 precedent): one fenced single-cell pasture
    /// on cell 3, so a new pasture fenced next to it as a separate
    /// pasture shares exactly one already-built edge and therefore adds
    /// exactly 3 new segments - the geometry the printed \"2 wood for 3
    /// fences\" tier needs (a first pasture anywhere needs 4 segments).
    /// Cell 4 borders only cell 3 on the 5x3 grid among the pasture
    /// cells, so the +3 is independent of the farm's other cells.
    fn seed_adjacent_pasture(player: &mut Player) {
        player.farm[3].tile = crate::model::Tile::Pasture { id: 0 };
        player.pastures.push(crate::model::Pasture {
            id: 0,
            cells: vec![3],
            animal: None,
            quantity: 0,
        });
        player.fences.extend(crate::model::cell_edges(3));
    }

    /// Runs one production round-start dispatch for a lone E088 owner.
    fn dispatch_round_start(player: &mut Player, round: u8) {
        let set = CardSet {
            definitions: vec![card_definition()],
        };
        let mut players = vec![player.clone()];
        let mut cards = CardState::default();
        let mut improvement_market = Vec::new();
        let mut delayed_well = BTreeMap::new();
        let mut event_budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut players,
            &mut cards,
            &mut improvement_market,
            &mut delayed_well,
            round,
            &BTreeSet::new(),
            &mut BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            &[],
        )
        .expect("E088 round-start dispatch");
        *player = players[0].clone();
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn e088_definition_matches_the_ledger_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, CARD);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no individual cost");
        assert_eq!(card.points, 0, "no printed points");
        assert_eq!(card.use_limit, None);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::StartRoundBuildFencesIfStoneHouse {
                options: printed_options(),
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E088 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "柵作りの達人");
        assert_eq!(spec["identity"]["name_en"], "Master Fencer");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "round_start");
        assert_eq!(effect["conditions"][0]["predicate"], "house_is");
        assert_eq!(effect["conditions"][0]["params"]["house"], "stone");
        assert_eq!(effect["steps"][0]["operation"], "other");
        assert_eq!(
            effect["steps"][0]["params"]["action"],
            "may_pay_2_wood_for_3_fences_or_3_wood_for_4_fences"
        );
        assert_eq!(effect["optional"].as_bool(), Some(true));
        assert_eq!(effect["frequency"], "once_per_round");

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E088 contract JSON");
        let cases: Vec<&str> = contract["cases"]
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
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec!["E088-normal", "E088-not-stone-house", "E088-both-options"]
        );
        assert_eq!(
            contract["cases"][0]["action"]["pay_2_wood_for_3_fences"].as_bool(),
            Some(true)
        );
        assert_eq!(contract["cases"][0]["expected"]["wood"], 3);
        assert_eq!(contract["cases"][0]["expected"]["fences"], 3);
        assert_eq!(
            contract["cases"][2]["action"]["pay_3_wood_for_4_fences"].as_bool(),
            Some(true)
        );
        assert_eq!(contract["cases"][2]["expected"]["wood"], 3);
        assert_eq!(contract["cases"][2]["expected"]["fences"], 4);
    }

    #[test]
    fn e088_is_registered_once_and_playable_in_every_default_pool() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        let definition = card_definition();
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let found = set.definition(CARD).expect("E088 in the default pool");
            assert_eq!(found.kind, CardKind::Occupation);
            assert_eq!(found.cost, definition.cost);
            assert_eq!(found.points, definition.points);
            assert_eq!(found.effects, definition.effects);
            assert_eq!(found.post_play, definition.post_play);
            // No cost and no prerequisite: playable at any round with an
            // empty supply, including before renovating to stone.
            for round in [1, 4, 7, 14] {
                assert!(can_play(&set, found, &Player::new(0, 0), round, 0));
            }
        }
    }

    // ---------------- round-start dispatch ----------------

    /// E088-normal: in a stone house with a recorded "2:3" plan, the
    /// round-start dispatch pays exactly 2 wood and builds exactly 3
    /// new fence segments (the seeded adjacent pasture makes the +3
    /// geometry reachable; see `seed_adjacent_pasture`). The plan is
    /// consumed, so the next round start without a fresh plan changes
    /// nothing.
    #[test]
    fn e088_round_start_pays_two_wood_and_builds_three_fences_in_a_stone_house() {
        let mut player = owner(House::Stone, 5);
        seed_adjacent_pasture(&mut player);
        let fences_before = player.fences.len();
        player.record_round_start_plan("E088", 2, RoundStartPlanChoice::Select("2:3".into()));
        dispatch_round_start(&mut player, 2);
        assert_eq!(player.supply.wood, 3, "exactly 2 wood paid");
        assert_eq!(player.fences.len(), fences_before + 3, "exactly 3 fence segments built");
        assert!(!player.pastures.is_empty(), "the fence encloses a pasture");

        let wood_before = player.supply.wood;
        let fences_before = player.fences.len();
        dispatch_round_start(&mut player, 3);
        assert_eq!(player.supply.wood, wood_before, "plan consumed: no repeat payment");
        assert_eq!(player.fences.len(), fences_before, "plan consumed: no repeat build");
    }

    /// E088-both-options: the higher tier pays exactly 3 wood and builds
    /// exactly 4 fence segments.
    #[test]
    fn e088_round_start_pays_three_wood_and_builds_four_fences_in_a_stone_house() {
        let mut player = owner(House::Stone, 6);
        player.record_round_start_plan("E088", 2, RoundStartPlanChoice::Select("3:4".into()));
        dispatch_round_start(&mut player, 2);
        assert_eq!(player.supply.wood, 3, "exactly 3 wood paid");
        assert_eq!(player.fences.len(), 4, "exactly 4 fence segments built");
        assert!(!player.pastures.is_empty(), "the fence encloses a pasture");
    }

    /// E088-not-stone-house: wood and clay houses pay nothing and build
    /// nothing, even with a recorded plan (the plan is still consumed).
    #[test]
    fn e088_round_start_builds_nothing_outside_a_stone_house() {
        for house in [House::Wood, House::Clay] {
            let mut player = owner(house, 5);
            player.record_round_start_plan(
                "E088",
                2,
                RoundStartPlanChoice::Select("2:3".into()),
            );
            dispatch_round_start(&mut player, 2);
            assert_eq!(player.supply.wood, 5, "{house:?} house pays no wood");
            assert!(player.fences.is_empty(), "{house:?} house builds no fence");
            assert!(player.pastures.is_empty(), "{house:?} house encloses nothing");
        }
    }

    /// Without a recorded plan (or with an explicit Skip) the card stays
    /// dormant even in a stone house: no payment, no fences.
    #[test]
    fn e088_without_a_plan_or_with_skip_stays_dormant() {
        let mut player = owner(House::Stone, 5);
        dispatch_round_start(&mut player, 2);
        assert_eq!(player.supply.wood, 5, "no plan: no payment");
        assert!(player.fences.is_empty(), "no plan: no fences");

        let mut skipping = owner(House::Stone, 5);
        skipping.record_round_start_plan("E088", 2, RoundStartPlanChoice::Skip);
        dispatch_round_start(&mut skipping, 2);
        assert_eq!(skipping.supply.wood, 5, "Skip plan: no payment");
        assert!(skipping.fences.is_empty(), "Skip plan: no fences");
    }

    /// A recorded plan the owner cannot afford is rejected atomically:
    /// no wood spent, no fences built.
    #[test]
    fn e088_unaffordable_plan_spends_nothing() {
        let mut player = owner(House::Stone, 1);
        player.record_round_start_plan("E088", 2, RoundStartPlanChoice::Select("2:3".into()));
        dispatch_round_start(&mut player, 2);
        assert_eq!(player.supply.wood, 1, "unaffordable tier pays nothing");
        assert!(player.fences.is_empty(), "unaffordable tier builds nothing");

        let mut player = owner(House::Stone, 2);
        player.record_round_start_plan("E088", 2, RoundStartPlanChoice::Select("3:4".into()));
        dispatch_round_start(&mut player, 2);
        assert_eq!(player.supply.wood, 2, "the 3-wood tier is unaffordable at 2 wood");
        assert!(player.fences.is_empty(), "the unaffordable tier builds nothing");
    }

    /// Each printed tier charges exactly its printed wood cost through
    /// the shared ops helper, and only in a stone house.
    #[test]
    fn e088_every_printed_tier_charges_its_cost_in_the_ops_helper() {
        for (choice, cost, fences) in [
            (FenceMasterChoice::Pay2WoodBuild3Fences, 2, 3),
            (FenceMasterChoice::Pay3WoodBuild4Fences, 3, 4),
        ] {
            let mut supply = Supply { wood: 6, ..Supply::default() };
            assert_eq!(
                apply_fence_master_round_start(&mut supply, true, Some(choice)),
                Ok(fences)
            );
            assert_eq!(supply.wood, 6 - cost);
            assert_eq!(
                apply_fence_master_round_start(&mut supply, false, Some(choice)),
                Ok(0),
                "a non-stone house never pays for {choice:?}"
            );
            assert_eq!(supply.wood, 6 - cost, "the non-stone call paid nothing");
        }
        let mut supply = Supply { wood: 6, ..Supply::default() };
        assert_eq!(
            apply_fence_master_round_start(&mut supply, true, None),
            Ok(0),
            "no choice, no payment"
        );
        assert_eq!(supply.wood, 6);
        let mut poor = Supply { wood: 1, ..Supply::default() };
        assert!(
            apply_fence_master_round_start(&mut poor, true, Some(FenceMasterChoice::Pay2WoodBuild3Fences)).is_err(),
            "cannot pay 2 wood with 1"
        );
        assert_eq!(poor.wood, 1, "a failed payment spends nothing");
    }

    #[test]
    fn e088_four_new_edges_along_an_existing_two_cell_pasture() {
        let mut player = owner(House::Stone, 9);
        crate::engine::build_pastures_with_plan(&mut player, &[vec![3, 4]], None, None).unwrap();
        let before = player.fences.clone();
        assert_eq!(player.supply.wood, 3);
        player.record_round_start_plan(CARD, 2, RoundStartPlanChoice::Select("3:4".into()));
        dispatch_round_start(&mut player, 2);
        assert!(before.is_subset(&player.fences));
        assert_eq!(player.fences.len(), before.len() + 4);
        assert_eq!(player.supply.wood, 0);
        assert_eq!(player.pastures.len(), 2);
    }

    // ---------------- live game ----------------

    /// Production path: playing E088 in a stone house and then opening
    /// the next round with a recorded plan pays the owner only.
    #[test]
    fn e088_next_round_start_after_play_builds_fences_for_the_owner_only() {
        let mut game = draft(CARD, 2);
        game.public.players[0].house = House::Stone;
        game.public.players[0].supply.wood = 5;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: CARD.to_owned() },
        })
        .expect("play E088 through Lessons");
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|card| card == CARD));
        assert!(game.public.players[0].fences.is_empty(), "playing builds nothing yet");
        seed_adjacent_pasture(&mut game.public.players[0]);
        let fences_before = game.public.players[0].fences.len();

        let wood_before = game.public.players[0].supply.wood;
        let other_wood_before = game.public.players[1].supply.wood;
        game.public.players[0].record_round_start_plan(
            "E088",
            2,
            RoundStartPlanChoice::Select("2:3".into()),
        );
        game.start_round().expect("open the next round");
        assert_eq!(game.public.players[0].supply.wood, wood_before - 2);
        assert_eq!(game.public.players[1].supply.wood, other_wood_before);
        assert_eq!(game.public.players[0].fences.len(), fences_before + 3);
        assert!(game.public.players[1].fences.is_empty());
    }

    /// Production path, negative case: a clay-house owner opening the
    /// next round with a recorded plan pays nothing and builds nothing.
    #[test]
    fn e088_next_round_start_in_a_clay_house_builds_nothing() {
        let mut game = draft(CARD, 2);
        game.public.players[0].house = House::Clay;
        game.public.players[0].supply.wood = 5;
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation { card_id: CARD.to_owned() },
        })
        .expect("play E088 through Lessons");
        assert!(game
            .public
            .players[0]
            .played_cards
            .iter()
            .any(|card| card == CARD));

        let wood_before = game.public.players[0].supply.wood;
        game.public.players[0].record_round_start_plan(
            "E088",
            2,
            RoundStartPlanChoice::Select("2:3".into()),
        );
        game.start_round().expect("open the next round");
        assert_eq!(game.public.players[0].supply.wood, wood_before);
        assert!(game.public.players[0].fences.is_empty());
    }
}
