// C157 資源分析者 (Resource Analyzer) - per-card definition (Issue #3444).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   各ラウンドの開始前、あなたの所有する建築資材2種類以上が他の全ての
//   プレイヤーより多ければ、食料1を得る。
// Before each round starts, if you hold strictly more than every other player
// in at least two of the building-resource kinds (wood, clay, reed, stone),
// gain 1 food.
//
// Cost: none (ledger cost `none`, spec play.cost []), printed points 0,
// post_play.destination `played_area`. Spec eligibility is 4 players only
// (2/3 = no, 4 = yes; the 2016 Consul Dirigens eligibility rule for C148-C168),
// encoded as the whole-card `Prerequisite { MinimumPlayers(4) }` guard exactly
// like A153/A161.
//
// Sources checked (2026-12-26; AGENTS.md #3). My own words only; no rulebook
// PDF, card image or card text is added to the repository or the PR.
// - In-repo authority: ledger row C157 (cost none, prerequisite none, points 0)
//   and data/bga-card-specs/C157.json (the printed effect is confirmed; the
//   only recorded blockers were the missing cross-player stock comparison
//   vocabulary, now implemented as
//   `CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll`).
// - Official 2016 revised Lookout rules: every player's supply of goods is
//   public information on the board, so comparing stocks across seats leaks no
//   hidden information; the trigger reads 「開始前」 and is judged at the
//   round-start dispatch (B070-parallel timing, recorded in the spec notes).
//   The card is a Consul Dirigens C-deck card (`base_2016 = no`) with no
//   card-specific official ruling recorded beyond the printed text.
// - Unofficial: BGA Japanese card wiki page https://agricola.cloudfree.jp/?p=2932
//   (recorded in the spec references, checked 2026-11-14) and the Unofficial
//   Compendium v4.1 C157 entry (checked 2026-12-04) both read the condition as
//   strictly more than ALL other players in at least 2 building-resource kinds
//   for 1 food before each round. Both agree with the ledger card_text, so
//   nothing is inferred.
//
// Mechanism: the round-start dispatcher snapshots every seat before the loop
// (`all_players`) and passes it to `resolve_start_round`. The new
// `CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll { min_kinds, good,
// amount }` variant is gated to `EventKind::RoundStart` by the condition scan
// and resolved in `src/card_events/resolve/start_round.rs` by
// `handle_start_round_gain_if_more_building_resources_than_all` in
// `src/card_events/round.rs`: a building-resource kind counts only when the
// owner's stock exceeds every other seat's stock (a tie disqualifies the
// kind), and `amount` of `good` is granted from the general supply when the
// count reaches `min_kinds`. Other seats' stocks are never touched.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains for
// C-prefixed ids, so C157 reaches the default registry and
// `card_set_for_game(4, true)` without a second definition site.
// Contract: data/bga-card-tests/C157.json (`C157-normal`, `C157-not-met`).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C157 資源分析者 (Resource Analyzer).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C157".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll {
                min_kinds: 2,
                good: Good::Food,
                amount: 1,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardEffect, CardKind,
        CardRequirement, PostPlayDestination,
    };
    use crate::model::{Config, Game, Good};
    use crate::registry::{build_default_registry, CardPool, EventKind};

    const ID: &str = "C157";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C157.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C157.json"
    ));

    fn config(seed: u64) -> Config {
        Config {
            seed,
            additional_action_space_enabled: false,
            players: 4,
        }
    }

    /// A 4-player game where seat 0 owns C157 (removed from every hand and the
    /// undealt pile first) and the four seats' building-resource stocks are
    /// `[wood, clay, reed, stone]` per seat.
    fn game_with_c157(seed: u64, stocks: [[u32; 4]; 4]) -> Game {
        let cfg = config(seed);
        let players = cfg.players;
        let mut game = Game::with_cards(cfg, card_set_for_game(players, true))
            .expect("valid 4-player card-enabled game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.players[0].played_cards.push(ID.to_owned());
        for (seat, stock) in stocks.iter().enumerate() {
            let supply = &mut game.public.players[seat].supply;
            supply.wood = stock[0];
            supply.clay = stock[1];
            supply.reed = stock[2];
            supply.stone = stock[3];
        }
        game
    }

    #[test]
    fn c157_definition_matches_the_printed_card_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(
            definition.cost,
            vec![] as Vec<(Good, u32)>,
            "the ledger cost is none"
        );
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::StartRoundGainIfMoreBuildingResourcesThanAll {
                    min_kinds: 2,
                    good: Good::Food,
                    amount: 1,
                },
            ],
            "4-player guard plus the round-start cross-player stock comparison"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C157 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "資源分析者");
        assert_eq!(spec["identity"]["name_en"], "Resource Analyzer");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["bga"]["eligibility"]["3"], "no");
        assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "round_start");
        assert_eq!(effect["optional"], serde_json::json!(false));
        assert_eq!(effect["frequency"], "per_round");
        assert_eq!(effect["decision_owner"].as_str(), Some("none"));
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "gain_resource");
        assert_eq!(step["target"], "owner");
        assert_eq!(step["params"]["good"], "food");
        assert_eq!(step["params"]["amount"], 1);

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C157 contract JSON");
        let cases = contract["cases"].as_array().expect("contract cases");
        let case_ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["C157-normal", "C157-not-met"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn c157_is_collected_once_and_only_pooled_at_four_players() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1, "one per-card definition site");
        assert_eq!(collected[0], card_definition());

        assert!(
            verified_band_c_cards().iter().any(|card| card.id == ID),
            "verified_band_c_cards chains the C-prefixed per-card definitions"
        );
        assert!(
            card_set_for_game(4, true).definition(ID).is_some(),
            "C157 is dealt at four players"
        );
        assert!(
            card_set_for_game(2, true).definition(ID).is_none()
                && card_set_for_game(3, true).definition(ID).is_none(),
            "the 4-player-only guard keeps C157 out of 2/3-player pools"
        );

        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .card_id(ID)
            .expect("C157 must be registered in the default registry");
        assert!(!CardPool::new(&registry, 2).contains(card));
        assert!(!CardPool::new(&registry, 3).contains(card));
        assert!(CardPool::new(&registry, 4).contains(card));
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card));
    }

    /// Contract `C157-normal`: seat 0 holds 3 wood + 3 clay against every other
    /// seat's 2 wood + 2 clay, so two building-resource kinds (wood, clay) are
    /// strictly greater than all other players' stocks and seat 0 gains 1 food.
    #[test]
    fn c157_normal_gains_food_when_two_kinds_lead_everyone() {
        let mut game = game_with_c157(
            0xC157,
            [[3, 3, 0, 0], [2, 2, 5, 5], [2, 2, 5, 5], [2, 2, 5, 5]],
        );
        let food_before = game.public.players[0].supply.food;

        game.start_round().expect("round 1 start");
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 1,
            "C157-normal: two strictly-leading building resources grant 1 food"
        );
        // The other seats keep their stocks and gain nothing from C157.
        assert_eq!(game.public.players[1].supply.wood, 2);
        assert_eq!(game.public.players[1].supply.clay, 2);

        // The comparison is judged again before every round (per_round).
        game.start_round().expect("round 2 start");
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 2,
            "the gain repeats each round while the stocks still lead"
        );
    }

    /// Contract `C157-not-met`: only wood leads everyone (clay is tied with
    /// seat 1), so just one kind qualifies and no food is gained.
    #[test]
    fn c157_not_met_with_only_one_leading_kind_or_a_tie() {
        let mut game = game_with_c157(
            0xC156,
            [[3, 2, 0, 0], [2, 2, 0, 0], [2, 1, 0, 0], [2, 1, 0, 0]],
        );
        let foods_before: Vec<u32> = game.public.players.iter().map(|p| p.supply.food).collect();

        game.start_round().expect("round 1 start");
        for (seat, before) in foods_before.iter().enumerate() {
            assert_eq!(
                game.public.players[seat].supply.food, *before,
                "seat {seat}: a tie in clay leaves only 1 qualifying kind -> no gain"
            );
        }

        // A tie with ANY other seat disqualifies that kind even when the owner
        // beats the remaining seats (wood 3 vs 2,2,3 -> wood tied with seat 3).
        let mut game = game_with_c157(
            0xC155,
            [[3, 3, 0, 0], [2, 2, 0, 0], [2, 2, 0, 0], [3, 2, 0, 0]],
        );
        let food_before = game.public.players[0].supply.food;
        game.start_round().expect("round 1 start");
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "a tie with one seat disqualifies the kind, so only clay qualifies"
        );
    }
}
