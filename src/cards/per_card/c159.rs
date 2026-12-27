// C159 漁師の友人 (Fisherman's Friend) - per-card definition (Issue #3462).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (data/bga-card-base-ledger.csv card_text, the authoritative
// source for this card):
//   各ラウンドの開始時、置いてある食料が累積スペース「漁」よりも「小劇場」の
//   ほうが多い場合、その差分の食料を共通のストックから得る。
// At the start of each round, if the food standing on the 小劇場 (Traveling
// Players) accumulation space is greater than the food standing on 漁
// (Fishing), gain the difference in food from the general supply.
//
// Cost: none (ledger cost `none`, spec play.cost []), printed points 0,
// post_play.destination `played_area`. Spec eligibility is 4 players only
// (2/3 = no, 4 = yes; the 2016 Consul Dirigens eligibility rule for C148-C168),
// encoded as the whole-card `Prerequisite { MinimumPlayers(4) }` guard exactly
// like A153/A161.
//
// Sources checked (2026-12-26; AGENTS.md #3). My own words only; no rulebook
// PDF, card image or card text is added to the repository or the PR.
// - In-repo authority: ledger row C159 (cost none, prerequisite none, points 0)
//   and data/bga-card-specs/C159.json (the printed effect is confirmed; the
//   only recorded blockers were the missing two-space accumulation comparison
//   / difference vocabulary, now implemented as
//   `CardEffect::StartRoundGainAccumulationDifference`).
// - Official 2016 revised Lookout rules: goods on accumulation spaces stay on
//   the board until taken; a card that grants food "from the general supply"
//   never removes the standing food from the spaces it compares. The card
//   itself is a Consul Dirigens (E/F-era C-deck) card, `base_2016 = no`; the
//   spec records no card-specific official ruling beyond the printed text.
// - Unofficial: BGA Japanese card wiki page https://agricola.cloudfree.jp/?p=2930
//   (recorded in the spec references, checked 2026-11-14) and the Unofficial
//   Compendium v4.1 C159 entry (checked 2026-12-04) both read the trigger as
//   round start and the gain as the positive difference of 小劇場 over 漁.
//   Both agree with the ledger card_text, so nothing is inferred.
//
// Mechanism: the round-start dispatcher threads the live public
// `accumulations` map read-only through `DispatchContext`. The new
// `CardEffect::StartRoundGainAccumulationDifference { higher, lower, good }`
// variant is gated to `EventKind::RoundStart` by the condition scan and
// resolved in `src/card_events/resolve/start_round.rs` by
// `handle_start_round_gain_accumulation_difference` in
// `src/card_events/round.rs`: it reads both spaces from the map and grants
// `higher.saturating_sub(lower)` of `good` (0 grants nothing) without mutating
// the map. The comparison semantics mirror
// `crate::space_accum::compare_accumulation_spaces` /
// `diff_accumulation_spaces`.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_c_cards()` chains for
// C-prefixed ids, so C159 reaches the default registry and
// `card_set_for_game(4, true)` without a second definition site.
// Contract: data/bga-card-tests/C159.json (`C159-normal`, `C159-not-greater`).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for C159 漁師の友人 (Fisherman's Friend).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C159".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::StartRoundGainAccumulationDifference {
                higher: Space::TravelingPlayers,
                lower: Space::Fishing,
                good: Good::Food,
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
    use crate::model::{Config, Game, Good, Space};
    use crate::registry::{build_default_registry, CardPool, EventKind};

    const ID: &str = "C159";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C159.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C159.json"
    ));

    fn config(seed: u64) -> Config {
        Config {
            seed,
            additional_action_space_enabled: false,
            players: 4,
        }
    }

    /// A 4-player game where seat 0 owns C159 (removed from every hand and the
    /// undealt pile first) and the two compared accumulation spaces are set to
    /// `theater_before` / `fishing_before` before the round-start refill.
    fn game_with_c159(seed: u64, theater_before: u32, fishing_before: u32) -> Game {
        let cfg = config(seed);
        let players = cfg.players;
        let mut game = Game::with_cards(cfg, card_set_for_game(players, true))
            .expect("valid 4-player card-enabled game");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.players[0].played_cards.push(ID.to_owned());
        game.public
            .accumulations
            .insert(Space::TravelingPlayers, theater_before);
        game.public
            .accumulations
            .insert(Space::Fishing, fishing_before);
        game
    }

    #[test]
    fn c159_definition_matches_the_printed_card_spec_and_contract() {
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
                CardEffect::StartRoundGainAccumulationDifference {
                    higher: Space::TravelingPlayers,
                    lower: Space::Fishing,
                    good: Good::Food,
                },
            ],
            "4-player guard plus the round-start accumulation-difference gain"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C159 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "漁師の友人");
        assert_eq!(spec["identity"]["name_en"], "Fisherman's Friend");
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

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C159 contract JSON");
        let cases = contract["cases"].as_array().expect("contract cases");
        let case_ids: Vec<&str> = cases
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(case_ids, vec!["C159-normal", "C159-not-greater"]);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn c159_is_collected_once_and_only_pooled_at_four_players() {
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
            "C159 is dealt at four players"
        );
        assert!(
            card_set_for_game(2, true).definition(ID).is_none()
                && card_set_for_game(3, true).definition(ID).is_none(),
            "the 4-player-only guard keeps C159 out of 2/3-player pools"
        );

        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .card_id(ID)
            .expect("C159 must be registered in the default registry");
        assert!(!CardPool::new(&registry, 2).contains(card));
        assert!(!CardPool::new(&registry, 3).contains(card));
        assert!(CardPool::new(&registry, 4).contains(card));
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card));
    }

    /// Contract `C159-normal`: before round 1 the theater holds 4 and Fishing
    /// holds 1; the round-start refill adds 1 to each (5 vs 2), so the owner
    /// gains the 3-food difference from the general supply while the standing
    /// food on both spaces stays untouched.
    #[test]
    fn c159_normal_gains_the_food_difference_each_round() {
        let mut game = game_with_c159(0xC159, 4, 1);
        let food_before = game.public.players[0].supply.food;

        game.start_round().expect("round 1 start");
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::TravelingPlayers)
                .copied(),
            Some(5),
            "theater keeps its 4 + the round refill"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing).copied(),
            Some(2),
            "Fishing keeps its 1 + the round refill"
        );
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 3,
            "C159-normal: gain 5 - 2 = 3 food"
        );

        // Each round: the next refill makes it 6 vs 3, so the difference is
        // granted again (per_round, not once per game).
        game.start_round().expect("round 2 start");
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 6,
            "the difference is granted every round"
        );
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::TravelingPlayers)
                .copied(),
            Some(6)
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing).copied(),
            Some(3)
        );
    }

    /// Contract `C159-not-greater`: Fishing holds more food than the theater,
    /// so the owner gains nothing and both spaces keep their standing food.
    #[test]
    fn c159_not_greater_grants_nothing() {
        let mut game = game_with_c159(0xC158, 1, 3);
        let food_before = game.public.players[0].supply.food;

        game.start_round().expect("round 1 start");
        assert_eq!(
            game.public.players[0].supply.food, food_before,
            "C159-not-greater: no food is gained when 漁 >= 小劇場"
        );
        assert_eq!(
            game.public
                .accumulations
                .get(&Space::TravelingPlayers)
                .copied(),
            Some(2)
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing).copied(),
            Some(4)
        );
    }

    /// Equal standing food (after the refill) is not "more", so nothing is
    /// granted; a player who does not own C159 never gains from it.
    #[test]
    fn c159_equal_counts_and_non_owners_gain_nothing() {
        let mut game = game_with_c159(0xC157, 2, 2);
        let foods_before: Vec<u32> = game.public.players.iter().map(|p| p.supply.food).collect();

        game.start_round().expect("round 1 start");
        for (seat, before) in foods_before.iter().enumerate() {
            assert_eq!(
                game.public.players[seat].supply.food, *before,
                "seat {seat}: equal counts (3 vs 3) grant nothing"
            );
        }
    }
}
