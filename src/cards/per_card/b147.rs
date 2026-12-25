// B147 Green Huntsman - per-card definition (Issue #3552).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed effect (own-words summary of the ledger card_text in
// data/bga-card-base-ledger.csv, B147): whenever the owner uses a wood
// accumulation space (Forest / Copse / Grove), after that use the owner may
// pay 1 grain to gain 1 wild boar.
//
// Cost: none. Points: 0. Post-play: played_area. Eligible at 3+ players
// only (spec eligibility "2": "no" -> CardRequirement::MinimumPlayers(3),
// the same pattern B142/B144 use in band_b.rs).
//
// Mechanism: one CardEffect::AfterWorkerOptionalPayGoodGainAnimal row per
// wood accumulation space, because that after-worker optional exchange
// variant is single-space. The owner's yes/no decision pauses the
// after-worker chain through the after_worker_optional payload, and the
// headless one-shot path declines it via PendingKind::default_resolution
// (B017/B060 precedent). No new vocabulary is introduced: this definition
// is byte-for-byte the former band_b.rs entry, moved here per Issue #3552's
// one-card-one-file rule. A second `id: "B147"` literal in band_b.rs would
// be a duplicate definition site that scripts/audit_card_reachability.py
// --check rejects.
//
// Registration: build.rs collects this file into
// all_per_card_definitions(), which verified_band_a_cards appends (the
// chain filters out only C-prefixed ids plus the exact exclusions D009 /
// A036 / D024 / D056 / A039 / D114), so B147 keeps reaching the default
// registry and the 3/4-player deal pools exactly once, with no band-file
// entry. verified_band_b_cards chains no per-card definitions, so it must
// not re-define B147.
//
// Sources (see data/bga-card-specs/B147.json): third-party BGA wiki card
// page (agricola.cloudfree.jp ?p=3110, checked 2026-11-14, unofficial) and
// the unofficial Compendium v4.1 entry (canonical animal name "wild boar",
// permanent effect, unofficial), cross-checked against the ledger
// card_text. No official Lookout ruling was needed: the printed text is
// unambiguous (pay 1 grain -> gain 1 boar after a wood accumulation use).
//
// Spec: data/bga-card-specs/B147.json (review.status `bga_checked`,
// unresolved_fields [], trigger `after_worker_space` on cumulative_wood,
// optional exchange grain 1 -> boar 1, frequency `every_use`).
// Test contract: data/bga-card-tests/B147.json (`B147-normal`,
// `B147-not-triggered`).

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::{Animal, Good, Space};

/// Returns the CardDefinition for B147 Green Huntsman.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "B147".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3),
            },
            CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                space: Space::Forest,
                pay_good: Good::Grain,
                pay_amount: 1,
                animal: Animal::Boar,
                amount: 1,
            },
            CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                space: Space::Copse,
                pay_good: Good::Grain,
                pay_amount: 1,
                animal: Animal::Boar,
                amount: 1,
            },
            CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                space: Space::Grove,
                pay_good: Good::Grain,
                pay_amount: 1,
                animal: Animal::Boar,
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
        all_per_card_definitions, can_play, card_set_for_game, verified_band_a_cards,
        verified_band_b_cards, CardEffect, CardKind, CardRequirement, CardSet,
    };
    use crate::model::{Animal, Good, Player, Space};
    use crate::registry::build_default_registry;
    use std::collections::BTreeMap;

    const ID: &str = "B147";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/B147.json"
    ));

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/B147.json"
    ));

    fn single_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    /// Definition parity with the printed card, the spec and the test
    /// contract: occupation, no cost, 0 points, played_area post-play, the
    /// MinimumPlayers(3) prerequisite (spec eligibility "2": "no"), and one
    /// AfterWorkerOptionalPayGoodGainAnimal row per wood accumulation space
    /// (Forest / Copse / Grove), each paying 1 grain for 1 boar.
    #[test]
    fn b147_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("B147 contract JSON");
        assert_eq!(contract["card_id"], ID);
        assert_eq!(contract["cases"][0]["id"], "B147-normal");
        assert_eq!(
            contract["cases"][0]["expected"],
            serde_json::json!({"grain_spent": 1, "boar_gained": 1})
        );
        assert_eq!(contract["cases"][1]["id"], "B147-not-triggered");
        assert_eq!(
            contract["cases"][1]["expected"],
            serde_json::json!({"grain_spent": 0, "boar_gained": 0})
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B147 spec JSON");
        assert_eq!(spec["identity"]["name_en"], "Huntsman");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["play"]["printed_points"], serde_json::json!(0));
        assert_eq!(spec["bga"]["eligibility"]["2"], "no");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty(), "no cost");
        assert_eq!(card.points, 0);
        assert_eq!(card.use_limit, None);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(3),
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Forest,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Copse,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
                CardEffect::AfterWorkerOptionalPayGoodGainAnimal {
                    space: Space::Grove,
                    pay_good: Good::Grain,
                    pay_amount: 1,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ]
        );
    }

    /// The per-card wiring: build.rs collects this file exactly once into
    /// `all_per_card_definitions()`, which `verified_band_a_cards` appends so
    /// B147 keeps reaching the default registry and the 3/4-player deal
    /// pools while staying out of the 2-player pool (the MinimumPlayers(3)
    /// redraw gate). The band-B pool chains no per-card definitions, so no
    /// band collector may re-define B147 (a second site would be a duplicate
    /// the reachability audit rejects).
    #[test]
    fn b147_is_auto_collected_once_and_registered() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|card| card.id == ID)
            .collect();
        assert_eq!(collected.len(), 1, "collected exactly once");
        assert_eq!(collected[0], card_definition());
        assert!(
            verified_band_a_cards().iter().any(|card| card.id == ID),
            "B147 must be collected into verified_band_a_cards"
        );
        assert!(
            !verified_band_b_cards().iter().any(|card| card.id == ID),
            "verified_band_b_cards must not re-define B147"
        );
        assert!(
            card_set_for_game(2, true).definition(ID).is_none(),
            "B147 must stay out of the two-player pool (eligibility 2:no)"
        );
        for players in [3usize, 4] {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "B147 must be dealt at {players} players"
            );
            assert!(
                card_set_for_game(players, false).definition(ID).is_none(),
                "B147 must be absent when cards are disabled"
            );
        }
        let registry = build_default_registry().expect("default registry must build");
        let card = registry
            .get_by_external(ID)
            .expect("B147 must stay catalogued in the default registry");
        assert_eq!(card.to_card_definition(), card_definition());
    }

    /// MinimumPlayers is a registry-pool gate, not a can_play guard:
    /// prerequisites_met treats MinimumPlayers(_) as satisfied (the
    /// player count is only known to the live engine context), and the
    /// card is kept out of the 2-player deal pool by the registry's
    /// player-count projection (asserted in the registration test above).
    /// Through can_play itself the card is playable at any round.
    #[test]
    fn b147_minimum_players_is_a_pool_gate_not_a_can_play_guard() {
        let set = single_set();
        let def = card_definition();
        let player = Player::new(0, 0);
        assert!(
            can_play(&set, &def, &player, 2, 0),
            "pool gate, not a can_play guard"
        );
        assert!(can_play(&set, &def, &player, 3, 0), "3 players: playable");
    }

    /// Drive the after-worker dispatch on `space` with `grain` in supply and
    /// return the paused decision (if any). Mirrors the former band-B test
    /// helper, now over the single-definition set.
    fn b147_after_worker_decision(
        space: Space,
        grain: u32,
    ) -> Option<crate::pending::PendingDecision> {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        let set = single_set();
        let mut p = Player::new(0, 0);
        p.played_cards.push(ID.into());
        p.supply.grain = grain;
        let mut cards = CardState::default();
        let mut players = vec![p];
        let mut market = Vec::new();
        let mut well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses: BTreeMap<String, u32> = BTreeMap::new();
        let card_use_limits: BTreeMap<String, u32> = BTreeMap::new();
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            5,
            0,
            &used_spaces,
            &mut BTreeMap::new(),
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &mut BTreeMap::new(),
            &card_use_limits,
            &mut pending,
            true,
            &mut BTreeMap::new(),
        )
        .unwrap();
        pending
    }

    fn b147_apply(decision: &crate::pending::PendingDecision, grain: u32, pay: bool) -> Player {
        let mut p = Player::new(0, 0);
        p.supply.grain = grain;
        crate::card_events::apply_after_worker_optional_decision(
            decision,
            &mut p,
            &mut BTreeMap::new(),
            &mut BTreeMap::new(),
            None,
            5,
            pay,
        )
        .expect("optional decision resolution applies");
        p
    }

    /// Contract `B147-normal`: using a wood cumulative space with pay_grain
    /// true spends exactly 1 grain and gains exactly 1 boar (Grove).
    #[test]
    fn b147_normal_pays_one_grain_for_one_boar() {
        let decision = b147_after_worker_decision(Space::Grove, 2)
            .expect("an affordable owner pauses on the pay decision");
        let p = b147_apply(&decision, 2, true);
        assert_eq!(p.supply.grain, 1, "exactly 1 grain is paid");
        assert_eq!(p.animal_count(Animal::Boar), 1, "exactly 1 boar is gained");
    }

    /// Contract `B147-not-triggered`: declining spends nothing and gains
    /// nothing (Forest).
    #[test]
    fn b147_declined_gains_nothing_and_spends_nothing() {
        let decision = b147_after_worker_decision(Space::Forest, 1)
            .expect("an affordable owner pauses on the pay decision");
        let p = b147_apply(&decision, 1, false);
        assert_eq!(p.supply.grain, 1, "decline spends nothing");
        assert_eq!(p.animal_count(Animal::Boar), 0, "decline gains no boar");
    }

    /// Without grain no decision is offered, and a non-wood space never
    /// triggers the effect.
    #[test]
    fn b147_not_triggered_without_grain_or_on_other_spaces() {
        assert!(b147_after_worker_decision(Space::Grove, 0).is_none());
        assert!(b147_after_worker_decision(Space::Fishing, 2).is_none());
        assert!(b147_after_worker_decision(Space::ClayPit, 2).is_none());
    }

    /// Copse is the second wood accumulation space row; the headless
    /// one-shot default declines the optional pay (B017/B060 precedent).
    #[test]
    fn b147_copse_row_pays_and_headless_default_declines() {
        let decision = b147_after_worker_decision(Space::Copse, 1)
            .expect("an affordable owner pauses on the pay decision");
        let p = b147_apply(&decision, 1, true);
        assert_eq!(p.supply.grain, 0);
        assert_eq!(p.animal_count(Animal::Boar), 1);
        let resolution = decision
            .kind
            .default_resolution()
            .expect("B147 is on the headless decline list");
        assert!(matches!(
            resolution,
            crate::pending::PendingResolution::Custom { .. }
        ));
    }

    /// Each wood space row pays independently: paying on Grove leaves the
    /// grain at 1 (2 - 1) with exactly one boar, and the dispatch completes.
    #[test]
    fn b147_pays_wheat_after_wood_space_resolves() {
        let decision = b147_after_worker_decision(Space::Grove, 2)
            .expect("an affordable owner pauses on the pay decision");
        let p = b147_apply(&decision, 2, true);
        assert_eq!(p.supply.grain, 1, "exactly 1 grain is paid");
        assert_eq!(p.animal_count(Animal::Boar), 1, "exactly 1 boar is gained");
    }

    /// Zero grain offers no decision on any wood space, and the after-worker
    /// dispatch completes without pausing.
    #[test]
    fn b147_no_trigger_when_wheat_is_zero_and_space_use_still_completes() {
        assert!(
            b147_after_worker_decision(Space::Grove, 0).is_none(),
            "no decision when grain is zero"
        );
        assert!(
            b147_after_worker_decision(Space::Forest, 0).is_none(),
            "no decision when grain is zero on Forest"
        );
        assert!(
            b147_after_worker_decision(Space::Copse, 0).is_none(),
            "no decision when grain is zero on Copse"
        );
        assert!(b147_after_worker_decision(Space::Fishing, 2).is_none());
        assert!(b147_after_worker_decision(Space::ClayPit, 2).is_none());
    }
}
