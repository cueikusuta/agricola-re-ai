// D083 残飯 (Pigswill) - per-card definition (Issue #3115).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv `card_text`, the authoritative
// source named by the Issue): every use of the 柵の建設 (Build Fences) action
// space grants 1 additional wild boar.
//
// Cost: the ledger's base-cost column is `unknown` and its
// `alternative_cost_notes` column records 「2 飯/1 小麦」. The card spec
// (data/bga-card-specs/D083.json) reads that printed cost line as the
// either/or cost itself — `play.cost: null` with a `cost_expr` of
// `one_of` 2 food / 1 grain — so there is no separate base resource cost, the
// same shape A004 幅木 uses. The in-repo check behind that reading is the
// third-party BGA card wiki page the spec records in `bga.references`
// (agricola.cloudfree.jp ?p=2838, checked 2026-11-09); it is a secondary
// source, not the official printed card, and AGENTS §6 keeps card images and
// the official PDF out of this repository. Because the base cost is only
// settled through that secondary source, the spec's `review.status` stays
// `needs_resolution` and its unresolved `play.cost` field is left as
// recorded; neither the spec JSON nor the ledger CSV is changed here.
//
// The play path therefore keeps an empty base `cost` and pays the chosen
// option through `CardEffect::OnPlayPayAlternativeCost`; the shared OR-cost
// validation requires `Detail::PlayMinorChoice { option }` and rejects a
// plain `Detail::PlayMinor`.
//
// Effect: `CardEffect::AfterWorkerGainAnimal { space: Fencing, animal: Boar,
// amount: 1 }` rides the shared after-worker scan (the C147 牛の飼育士 shape)
// and pauses on the common animal-placement decision, so the gained boar is
// placed with the standard AnimalPlan vocabulary. Another player's use of the
// space never triggers the owner's copy (contract `D083-not-triggered`).
//
// Registration: build.rs auto-collects this file into
// all_per_card_definitions(), which verified_band_a_cards() chains, so the
// definition rejoins the registered pools exactly once. The former band-D
// entry was removed from src/cards/band_d.rs in this change: a second
// `id: "D083"` literal would be a duplicate definition site that
// scripts/audit_card_reachability.py --check rejects.
//
// Spec: data/bga-card-specs/D083.json; contract data/bga-card-tests/D083.json.

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Animal, Good, Space};

/// Returns the CardDefinition for D083 残飯 (Pigswill).
///
/// Minor improvement, no separate base resource cost (the printed either/or
/// cost of 2 food or 1 grain rides on `OnPlayPayAlternativeCost`), no
/// prerequisite, 0 printed points, and the played-area destination.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D083".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayPayAlternativeCost {
                options: vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]],
            },
            CardEffect::AfterWorkerGainAnimal {
                space: Space::Fencing,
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
        all_per_card_definitions, card_set_for_game, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::model::{Animal, Good, Player, Space};

    const CARD: &str = "D083";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D083.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D083.json"
    ));

    fn d083_set() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d083_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(
            definition.cost.is_empty(),
            "the either/or cost leaves no separate base resource cost"
        );
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(
            definition.effects,
            vec![
                CardEffect::OnPlayPayAlternativeCost {
                    options: vec![vec![(Good::Food, 2)], vec![(Good::Grain, 1)]],
                },
                CardEffect::AfterWorkerGainAnimal {
                    space: Space::Fencing,
                    animal: Animal::Boar,
                    amount: 1,
                },
            ]
        );
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D083 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "残飯");
        assert_eq!(spec["identity"]["name_en"], "Pigswill");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        // The ledger's base cost is `unknown`; the spec records the printed
        // either/or cost as `cost_expr` with `cost: null`.
        assert!(spec["play"]["cost"].is_null(), "no separate base cost");
        assert_eq!(spec["play"]["cost_expr"]["type"], "one_of");
        let options = spec["play"]["cost_expr"]["options"]
            .as_array()
            .expect("cost options");
        assert_eq!(options.len(), 2, "2 food or 1 grain");
        assert_eq!(options[0]["item"]["good"], "food");
        assert_eq!(options[0]["item"]["amount"], 2);
        assert_eq!(options[1]["item"]["good"], "grain");
        assert_eq!(options[1]["item"]["amount"], 1);
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(effect["conditions"][0]["predicate"], "worker_space_used");
        assert_eq!(effect["conditions"][0]["params"]["space"], "fencing");
        assert_eq!(effect["steps"][0]["operation"], "gain_resource");
        assert_eq!(effect["steps"][0]["target"], "owner");
        assert_eq!(effect["steps"][0]["params"]["good"], "boar");
        assert_eq!(effect["steps"][0]["params"]["amount"], 1);
        assert_eq!(effect["optional"], false);
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(effect["duration"], "permanent");
        // The printed cost is only settled through the secondary wiki source,
        // so the spec must keep the base cost open instead of claiming a
        // verified one (AGENTS §3).
        let unresolved: Vec<&str> = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved fields")
            .iter()
            .map(|field| field.as_str().expect("field"))
            .collect();
        assert!(
            unresolved
                .iter()
                .any(|field| field.starts_with("play.cost:")),
            "the base resource cost must stay recorded as unresolved: {unresolved:?}"
        );
        assert_ne!(
            spec["review"]["status"], "bga_checked",
            "an unresolved base cost must not be marked bga_checked"
        );

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("D083 contract");
        let contract: Vec<&str> = tests["cases"]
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
        assert_eq!(contract, spec_ids, "spec ids must match the contract");
        assert_eq!(contract, vec!["D083-normal", "D083-not-triggered"]);

        let normal = &tests["cases"][0];
        assert_eq!(normal["setup"]["boar"], 0);
        assert_eq!(normal["action"]["use_space"], "fencing");
        assert_eq!(normal["expected"]["boar_delta"], 1);
        let not_triggered = &tests["cases"][1];
        assert_eq!(not_triggered["action"]["use_space"], "forest");
        assert_eq!(not_triggered["expected"]["boar_delta"], 0);
    }

    // Issue #3115 completion condition: build.rs collects the file once and
    // every player count sees the card in the registered game pool.
    #[test]
    fn d083_is_collected_and_registered_exactly_once() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs must collect D083 exactly once"
        );
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("D083 must join the registered game card set");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(
                card.effects,
                card_definition().effects,
                "the registry copy must be the per-card definition"
            );
        }
    }

    // ---------------- after-worker trigger ----------------

    /// The production after-worker dispatcher: the owner's Fencing use must
    /// pause on the shared animal-placement decision (boar, 1) while every
    /// other space and every other actor's use stays silent. The boar is not
    /// a supply good, so the owner state itself is unchanged until the
    /// placement decision is resolved.
    #[test]
    fn d083_owner_fencing_use_offers_boar_placement() {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use crate::pending::{PendingDecision, PendingKind};
        use std::collections::{BTreeMap, BTreeSet};

        fn dispatch(
            set: &CardSet,
            owner: &Player,
            actor: usize,
            space: Space,
        ) -> (Player, Option<PendingDecision>) {
            let mut cards = CardState::default();
            let mut players = vec![owner.clone(), Player::new(1, 0)];
            let mut market: Vec<crate::model::Improvement> = vec![];
            let mut delayed_well = BTreeMap::new();
            let mut event_budget = 64u32;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending: Option<PendingDecision> = None;
            let used_spaces = BTreeSet::new();
            let mut accumulations = BTreeMap::new();
            let animal_accumulations = BTreeMap::new();
            dispatch_after_worker(
                set,
                actor,
                space,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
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
                &mut BTreeMap::new(),
            )
            .expect("dispatch must succeed");
            (players[0].clone(), pending)
        }

        let set = d083_set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(CARD.into());

        // Contract `D083-normal`: the Fencing use grants the extra boar.
        let (owner_after, pending) = dispatch(&set, &owner, 0, Space::Fencing);
        assert!(matches!(
            &pending
                .expect("the owner's Fencing use must pause for placement")
                .kind,
            PendingKind::ChooseAnimalPlacement {
                animal: Animal::Boar,
                amount: 1,
                ..
            }
        ));
        assert_eq!(
            owner_after.supply, owner.supply,
            "the gained boar is not a supply good"
        );

        // Contract `D083-not-triggered`: only 柵の建設 fires the card.
        let (_, other_space_pending) = dispatch(&set, &owner, 0, Space::Forest);
        assert!(
            other_space_pending.is_none(),
            "only the Fencing space triggers D083"
        );
        let (_, other_actor_pending) = dispatch(&set, &owner, 1, Space::Fencing);
        assert!(
            other_actor_pending.is_none(),
            "another player's Fencing use must not trigger the owner's D083"
        );

        // An unplayed copy stays silent on the owner's own Fencing use.
        let (_, unplayed_pending) = dispatch(&set, &Player::new(0, 0), 0, Space::Fencing);
        assert!(
            unplayed_pending.is_none(),
            "the effect needs D083 in the played area"
        );
    }

    // ---------------- engine production path ----------------

    /// Two-player engine game with one `D083` in seat 0's minor slot (the
    /// band-D `d055_engine_game` recipe: the verified two-player preset plus
    /// the card itself, projected, with explicit 7+7 hands).
    fn d083_engine_game() -> crate::model::Game {
        use crate::cards::verified_basic_card_set;
        use crate::model::{Config, Game};

        let mut card_set = verified_basic_card_set(2).expect("verified basic card set");
        card_set.definitions.push(card_definition());
        let card_set = card_set
            .projected_for_players(2)
            .expect("projected 2p card set");

        let occs: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .take(14)
            .collect();
        let minors: Vec<String> = card_set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != CARD)
            .map(|c| c.id.clone())
            .take(13)
            .collect();
        assert_eq!(occs.len(), 14);
        assert_eq!(minors.len(), 13);

        let mut hand0 = Vec::with_capacity(14);
        hand0.extend(occs[0..7].iter().cloned());
        hand0.push(CARD.to_owned());
        hand0.extend(minors[0..6].iter().cloned());

        let hand1: Vec<String> = occs[7..14]
            .iter()
            .chain(minors[6..13].iter())
            .cloned()
            .collect();

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            card_set,
            vec![hand0, hand1],
            0,
        )
        .expect("explicit 7+7 hands")
    }

    /// Play path: the plain `PlayMinor` detail is rejected because the OR
    /// cost demands a choice; each chosen option pays exactly its own goods,
    /// and D083 stays in the played area (ongoing card, not a pass-left
    /// one-shot).
    #[test]
    fn d083_play_pays_chosen_alternative_cost_and_stays_in_played_area() {
        use crate::engine::{Action, Detail};
        use crate::model::Space;

        let mut game = d083_engine_game();
        game.public.players[0].supply.set(Good::Food, 3);
        game.public.players[0].supply.set(Good::Grain, 1);

        let rejected = game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.into(),
            },
        });
        assert!(
            rejected.is_err(),
            "the OR cost requires the PlayMinorChoice detail"
        );

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: CARD.into(),
                option: 0,
            },
        })
        .expect("play D083 with 2 food");
        assert_eq!(game.public.players[0].supply.food, 1, "2 food paid");
        assert_eq!(game.public.players[0].supply.grain, 1, "grain untouched");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert!(
            !game.cards.hands[1].iter().any(|id| id == CARD),
            "D083 is an ongoing card and must not pass left"
        );

        // Return the card to the hand and replay it with the grain option.
        game.cards.hands[0].push(CARD.to_owned());
        game.public.players[0].played_cards.retain(|id| id != CARD);
        game.public.used.remove(&Space::MeetingPlace);
        game.public.workers_placed[0] = 0;
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: CARD.into(),
                option: 1,
            },
        })
        .expect("play D083 with 1 grain");
        assert_eq!(game.public.players[0].supply.grain, 0, "1 grain paid");
        assert_eq!(game.public.players[0].supply.food, 1, "food untouched");
    }

    /// Full chain on the real work path: play D083, use 柵の建設 (Fencing) to
    /// build a pasture — the use pauses on the boar-placement decision and
    /// the owner's plan places the gained boar in that new pasture.
    #[test]
    fn d083_fencing_use_pauses_and_places_gained_boar_in_new_pasture() {
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::model::{RoundCard, Space};
        use crate::pending::{PendingKind, PendingResolution, Transition};

        let mut game = d083_engine_game();
        game.public.players[0].supply.set(Good::Food, 3);
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinorChoice {
                card_id: CARD.into(),
                option: 0,
            },
        })
        .expect("play D083 with 2 food");

        // Re-use the round for the Fencing placement; reveal Fencing in case
        // the shuffled stage-1 deck has not revealed it in round 1 yet.
        if !game.public.revealed.contains(&RoundCard::Fencing) {
            game.public.revealed.push(RoundCard::Fencing);
        }
        game.public.workers_placed[0] = 0;
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Wood, 8);

        let Transition::Paused(pending) = game
            .apply_with_decisions(Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![6]],
                },
            })
            .expect("Fencing placement")
        else {
            panic!("D083 must pause for the boar placement decision");
        };
        assert!(matches!(
            &pending.kind,
            PendingKind::ChooseAnimalPlacement {
                animal: Animal::Boar,
                amount: 1,
                ..
            }
        ));

        game.resolve_pending_and_resume(PendingResolution::ChooseAnimalPlacement {
            plan: AnimalPlan {
                animal: Animal::Boar,
                to_pastures: vec![(0, 1)],
                to_stables: vec![],
                pet: false,
                cook: 0,
                discard: 0,
                to_cards: vec![],
            },
        })
        .expect("place the gained boar");
        assert_eq!(game.public.players[0].pastures.len(), 1);
        assert_eq!(
            game.public.players[0].pastures[0].animal,
            Some(Animal::Boar)
        );
        assert_eq!(game.public.players[0].pastures[0].quantity, 1);
    }
}
