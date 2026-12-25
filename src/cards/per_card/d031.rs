// D031 貯蔵部屋 (Storeroom) - per-card definition (Issue #3047, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Migrated from band_d.rs together with its tests. A second `id: "D031"`
// literal in the band would be a duplicate definition site, which
// scripts/audit_card_reachability.py --check rejects.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination, ScoreBonusRule};
use crate::model::Good;

/// Returns the CardDefinition for D031 貯蔵部屋 (Storeroom).
///
/// Minor improvement, cost 1 wood + 2 stone, 1 printed point, no
/// prerequisite. The authoritative text is the `card_text` column of row D031
/// in `data/bga-card-base-ledger.csv`: at scoring, each grain + vegetable pair
/// is worth half a bonus point, rounded up, and every crop the owner has in
/// stock or on fields counts.
///
/// The arithmetic lives in the card-dedicated op
/// `crate::player_targeting::storeroom_grain_vegetable_pair_bonus`:
/// - pairs = min(total grain, total vegetables);
/// - the totals cover the supply, planted field tiles, and card fields
///   (`Player::total_crop`), plus the vegetables B133 村の農婦 grants at the
///   start of scoring;
/// - the half points are summed first and rounded up once.
///
/// Reached through the build.rs per-card collector: `verified_band_a_cards`
/// appends the per-card definitions and the registry groups cards by external
/// id, so the card id and the deal pools are the same as before the migration.
/// Spec: data/bga-card-specs/D031.json; contract cases:
/// data/bga-card-tests/D031.json (`D031-pairs`, `D031-no-crops`).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D031".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1), (Good::Stone, 2)],
        points: 1,
        effects: vec![CardEffect::EndGameBonus {
            rule: ScoreBonusRule::GrainVegetablePairsHalfPoint,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::card_field::{register_card_field, sow_card_field, CardFieldCrop, CardFieldSpec};
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, end_game_bonus, play,
        verified_b_afterworker_simple_cards, verified_basic_card_set, CardEffect, CardKind,
        CardSet, PostPlayDestination, ScoreBonusRule,
    };
    use crate::model::{Crop, Good, Improvement, Player, Tile};
    use crate::player_targeting::{grain_vegetable_pairs, storeroom_grain_vegetable_pair_bonus};
    use crate::score::{score, score_with_cards, standings_with_cards};

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D031.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D031.json"
    ));

    fn set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// A player with D031 in front of them and the given crops in stock.
    fn owner(grain: u32, vegetable: u32) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push("D031".to_owned());
        player.supply.grain = grain;
        player.supply.vegetable = vegetable;
        player
    }

    fn field(crop: Crop, remaining: u8) -> Tile {
        Tile::Field {
            crop: Some(crop),
            remaining,
        }
    }

    // ---------------- definition and registration ----------------

    #[test]
    fn d031_definition_matches_the_ledger_row_and_spec() {
        let card = card_definition();
        assert_eq!(card.id, "D031");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Stone, 2)]);
        assert_eq!(card.points, 1);
        assert!(card.use_limit.is_none());
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        // The only effect is the scoring rule: the card has no prerequisite.
        assert_eq!(
            card.effects,
            vec![CardEffect::EndGameBonus {
                rule: ScoreBonusRule::GrainVegetablePairsHalfPoint,
            }]
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D031 spec is valid JSON");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["implementation_status"], "tested");
        assert_eq!(spec["play"]["printed_points"], 1);
    }

    /// build.rs collects the definition exactly once, and the default registry
    /// deals it unchanged at every player count. The two-player preset never
    /// contained D031, so it must stay out of there.
    #[test]
    fn d031_is_collected_once_and_joins_every_deal_pool() {
        let collected = all_per_card_definitions()
            .iter()
            .filter(|card| card.id == "D031")
            .count();
        assert_eq!(collected, 1);
        for players in 2..=4usize {
            let game_set = card_set_for_game(players, true);
            assert_eq!(
                game_set.definition("D031"),
                Some(&card_definition()),
                "{players}-player pool"
            );
        }
        let preset = verified_basic_card_set(2).expect("two-player preset");
        assert!(preset.definition("D031").is_none());
    }

    // ---------------- playing the card ----------------

    #[test]
    fn d031_needs_its_printed_cost_and_nothing_else() {
        let set = set();
        let card = card_definition();
        let mut player = Player::new(0, 0);
        player.supply.wood = 1;
        player.supply.stone = 2;
        assert!(can_play(&set, &card, &player, 1, 0));

        player.supply.stone = 1;
        assert!(!can_play(&set, &card, &player, 1, 0));
        let before = player.clone();
        let mut hand = vec!["D031".to_owned()];
        let kind = CardKind::MinorImprovement;
        assert!(play(&set, &mut hand, &mut player, "D031", kind, 1, 0).is_err());
        assert_eq!(hand, vec!["D031".to_owned()], "the card stays in hand");
        assert_eq!(player, before, "a refused play changes nothing");
    }

    // ---------------- scoring ----------------

    /// Both contract cases keep the fields empty, so the stock is the setup.
    #[test]
    fn d031_contract_cases_score_as_recorded() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("D031 contract is valid JSON");
        let cases = contract["cases"].as_array().expect("D031 cases");
        let ids: Vec<_> = cases
            .iter()
            .filter_map(|case| case["id"].as_str())
            .collect();
        assert_eq!(ids, vec!["D031-pairs", "D031-no-crops"]);

        for case in cases {
            let stock = |key: &str| {
                let amount = case["setup"][key].as_u64().expect("stock amount");
                u32::try_from(amount).expect("stock fits u32")
            };
            let player = owner(stock("grain_stock"), stock("vegetable_stock"));
            assert_eq!(
                Some(i64::from(end_game_bonus(&set(), crate::score::ScoringInput::new(&player, 0)))),
                case["expected"]["bonus_points"].as_i64(),
                "{}",
                case["id"]
            );
        }
    }

    /// A pair needs one of each, the surplus of either good is worthless, and
    /// the summed half points are rounded up once (1-2 pairs -> 1 point, 3-4
    /// pairs -> 2 points). Rounding each pair up would give 4 points at 4+4.
    #[test]
    fn d031_scores_half_a_point_per_pair_rounded_up_once() {
        for (grain, vegetable, expected) in [
            (0u32, 0u32, 0i32),
            (1, 0, 0),
            (0, 1, 0),
            (2, 0, 0),
            (1, 1, 1),
            (2, 1, 1),
            (1, 2, 1),
            (2, 2, 1),
            (3, 2, 1),
            (3, 3, 2),
            (4, 4, 2),
            (5, 4, 2),
            (5, 5, 3),
            (8, 6, 3),
        ] {
            assert_eq!(
                end_game_bonus(&set(), crate::score::ScoringInput::new(&owner(grain, vegetable), 0)),
                expected,
                "grain {grain} + vegetable {vegetable}"
            );
        }
    }

    #[test]
    fn d031_counts_stock_and_field_crops_alike() {
        let stock_only = owner(4, 4);
        assert_eq!(end_game_bonus(&set(), crate::score::ScoringInput::new(&stock_only, 0)), 2);

        // The same totals split between the stock and planted fields.
        let mut split = owner(2, 1);
        split.farm[2].tile = field(Crop::Grain, 2);
        split.farm[3].tile = field(Crop::Vegetable, 3);
        assert_eq!(end_game_bonus(&set(), crate::score::ScoringInput::new(&split, 0)), 2);

        // Field crops alone form pairs as well.
        let mut fields_only = owner(0, 0);
        fields_only.farm[2].tile = field(Crop::Grain, 3);
        fields_only.farm[3].tile = field(Crop::Vegetable, 2);
        assert_eq!(end_game_bonus(&set(), crate::score::ScoringInput::new(&fields_only, 0)), 1);
    }

    /// Crops planted on a card that acts as a field are field crops too.
    #[test]
    fn d031_counts_crops_on_card_fields() {
        let mut player = owner(3, 2);
        assert_eq!(end_game_bonus(&set(), crate::score::ScoringInput::new(&player, 0)), 1, "2 pairs");

        // Sowing moves 1 vegetable from the stock and adds 1 more: 1 + 2 = 3.
        register_card_field(&mut player, CardFieldSpec::standard("D025")).expect("card field");
        sow_card_field(&mut player, "D025", 0, CardFieldCrop::Vegetable, false).expect("sow");
        assert_eq!(player.supply.vegetable, 1);
        assert_eq!(end_game_bonus(&set(), crate::score::ScoringInput::new(&player, 0)), 2, "3 pairs");
    }

    /// B133 村の農婦 grants its vegetables at the start of scoring, so they
    /// pair up here just as they count for the ordinary vegetable category.
    #[test]
    fn d031_pairs_the_vegetables_b133_grants_before_scoring() {
        let mut set = set();
        set.definitions.extend(
            verified_b_afterworker_simple_cards()
                .into_iter()
                .filter(|card| card.id == "B133"),
        );
        let mut player = owner(3, 2);
        player.played_cards.push("B133".to_owned());

        // 1 minor and 1 occupation but no major: B133 grants nothing.
        let without_major = score_with_cards(crate::score::ScoringInput::new(&player, 0), &set);
        assert_eq!(without_major.categories["vegetables"], 2);
        assert_eq!(without_major.categories["card_bonus"], 1, "2 pairs");

        // One major completes the set: 2 in stock + 1 from B133 = 3 pairs.
        player.improvements.push(Improvement::Fireplace2);
        let with_major = score_with_cards(crate::score::ScoringInput::new(&player, 0), &set);
        assert_eq!(with_major.categories["vegetables"], 3);
        assert_eq!(with_major.categories["card_bonus"], 2, "3 pairs");

        // The multi-player ranking path counts the granted vegetable once.
        let standings = standings_with_cards(&crate::score::ScoringInput::with_uniform_hand_len(&[player.clone(), Player::new(1, 0)], 0), &set).unwrap();
        assert_eq!(standings.scores[0].categories["card_bonus"], 2);

        // A granted vegetable without a grain to match forms no pair.
        player.supply.grain = 2;
        assert_eq!(end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)), 1);
    }

    #[test]
    fn d031_without_the_card_scores_no_pair_bonus() {
        let mut player = owner(5, 5);
        player.played_cards.clear();
        assert_eq!(end_game_bonus(&set(), crate::score::ScoringInput::new(&player, 0)), 0);
    }

    #[test]
    fn d031_pair_helper_counts_every_crop_source() {
        let mut player = Player::new(0, 0);
        assert_eq!(grain_vegetable_pairs(&player, 0), 0);
        assert_eq!(storeroom_grain_vegetable_pair_bonus(&player, 0), 0);

        // Stock + fields: grain 3+1, vegetable 1+3.
        player.supply.grain = 3;
        player.supply.vegetable = 1;
        player.farm[2].tile = field(Crop::Grain, 1);
        player.farm[3].tile = field(Crop::Vegetable, 3);
        assert_eq!(grain_vegetable_pairs(&player, 0), 4);
        assert_eq!(storeroom_grain_vegetable_pair_bonus(&player, 0), 2);

        // With 4 grain, a granted fifth vegetable has no grain to pair with.
        assert_eq!(grain_vegetable_pairs(&player, 1), 4);

        // Grain 8+1, vegetable 3+3: the smaller total decides, and vegetables
        // granted at scoring raise it.
        player.supply.grain = 8;
        player.supply.vegetable = 3;
        assert_eq!(grain_vegetable_pairs(&player, 0), 6);
        assert_eq!(storeroom_grain_vegetable_pair_bonus(&player, 0), 3);
        assert_eq!(grain_vegetable_pairs(&player, 1), 7);
        assert_eq!(storeroom_grain_vegetable_pair_bonus(&player, 1), 4);
    }

    /// Playing D031 through the real play path pays 1 wood + 2 stone and
    /// records the printed point; `score_with_cards` then adds the pair bonus
    /// on top without touching the ordinary crop categories.
    #[test]
    fn d031_pair_bonus_reaches_the_final_score_total() {
        let set = set();
        let mut without = Player::new(0, 0);
        without.supply.grain = 4;
        without.supply.vegetable = 4;

        let mut with = without.clone();
        with.supply.wood = 1;
        with.supply.stone = 2;
        let mut hand = vec!["D031".to_owned()];
        let kind = CardKind::MinorImprovement;
        play(&set, &mut hand, &mut with, "D031", kind, 1, 0).expect("D031 plays for its cost");
        assert!(hand.is_empty());
        assert_eq!(with.played_cards, vec!["D031".to_owned()]);
        assert_eq!(with.card_points, 1, "printed point recorded on play");
        assert_eq!(with.supply.wood, 0);
        assert_eq!(with.supply.stone, 0);

        let plain = score(&without);
        let scored = score_with_cards(crate::score::ScoringInput::new(&with, 0), &set);
        assert_eq!(scored.total, plain.total + 1 + 2);
        assert_eq!(scored.categories["card_bonus"], 2);
        assert_eq!(scored.categories["grain"], plain.categories["grain"]);
        assert_eq!(
            scored.categories["vegetables"],
            plain.categories["vegetables"]
        );
    }
}
