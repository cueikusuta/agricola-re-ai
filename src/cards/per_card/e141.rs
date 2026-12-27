// E141 野菜販売人 (Vegetable Vendor) - per-card definition (Issue batch with
// C021). Plain line comments only: this file is pulled in via `include!`
// inside a generated `mod` block, where inner doc comments (`//!`) fail with
// E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): an occupation with no cost. Each time the owner uses the
// Major Improvement action space, the owner gains 1 vegetable. Each time the
// owner uses the Vegetable Seeds action space, the owner may optionally take
// one Major or Minor Improvement action.
//
// Cost/prerequisite/points agree between the ledger row (no cost, no
// prerequisite, 0 printed points) and data/bga-card-specs/E141.json. The card
// stays in the owner's played area (spec post_play `played_area`).
//
// Both halves use the after-worker dispatch vocabulary:
// 1. The Major Improvement space vegetable is the existing shared
//    `CardEffect::AfterWorkerGain { space, good, amount }` (owner-only, the
//    same variant band A/B/C cards use).
// 2. The Vegetable Seeds grant rides the new tail variant
//    `CardEffect::AfterWorkerSpaceOptionalImprovementAction`, which offers
//    the same payable candidate list as A095 (market majors plus hand minors)
//    through the shared `PendingKind::MajorOrMinorImprovementAction` decision
//    with `declinable: true` because the printed grant is optional.
// Spec: data/bga-card-specs/E141.json. Test contract:
// data/bga-card-tests/E141.json (E141-play / E141-major-improvement-space).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::{Good, Space};

/// Returns the CardDefinition for E141 野菜販売人 (Vegetable Vendor).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E141".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            // 「「大きい進歩」アクションスペースを使うたび、野菜1を得る。」
            CardEffect::AfterWorkerGain {
                space: Space::MajorImprovement,
                good: Good::Vegetable,
                amount: 1,
            },
            // 「「野菜の種」アクションスペースを使うたび、「大きい進歩」か
            // 「小さい進歩」のアクションを行える。」
            CardEffect::AfterWorkerSpaceOptionalImprovementAction {
                spaces: vec![Space::VegetableSeeds],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::dispatch_after_worker;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_a_cards, CardDefinition,
        CardEffect, CardKind, CardSet, CardState, PostPlayDestination,
    };
    use crate::model::{Good, Player, Space};
    use crate::pending::{PendingDecision, PendingKind};
    use crate::registry::{build_default_registry, EventKind};

    use super::card_definition;

    const ID: &str = "E141";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E141.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E141.json"
    ));

    fn e141_set() -> CardSet {
        CardSet {
            definitions: verified_band_a_cards(),
        }
    }

    fn set_with_test_minor() -> CardSet {
        let mut set = e141_set();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "TESTMINOR".to_owned(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        set
    }

    /// Drive the production after-worker dispatcher for `actor` using the
    /// given space. `hand` becomes the card owner's hand; `pause` is the
    /// dispatcher's pause-permitted flag.
    fn dispatch(
        set: &CardSet,
        owner: &Player,
        actor: usize,
        space: Space,
        hand: &[&str],
        pause: bool,
    ) -> (Vec<Player>, Option<PendingDecision>) {
        let mut cards = CardState {
            hands: vec![
                hand.iter().map(|id| (*id).to_owned()).collect(),
                Vec::new(),
            ],
            ..Default::default()
        };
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
            pause,
            &mut BTreeMap::new(),
        )
        .expect("the after-worker dispatch resolves");
        (players, pending)
    }

    #[test]
    fn e141_definition_matches_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert!(card.use_limit.is_none());
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::MajorImprovement,
                    good: Good::Vegetable,
                    amount: 1,
                },
                CardEffect::AfterWorkerSpaceOptionalImprovementAction {
                    spaces: vec![Space::VegetableSeeds],
                },
            ]
        );
        assert_eq!(card.effects[0].public_tag(), "after_worker_gain");
        assert_eq!(
            card.effects[1].public_tag(),
            "after_worker_space_optional_improvement_action"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E141 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "野菜販売人");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"],
            serde_json::json!({ "good": "vegetable", "amount": 1 })
        );
        assert_eq!(spec["effects"][1]["trigger"], "after_worker_space");
        assert_eq!(
            spec["effects"][1]["steps"][0]["operation"],
            "grant_action"
        );
        assert_eq!(
            spec["effects"][1]["steps"][0]["params"],
            serde_json::json!({ "action": "major_or_minor_improvement" })
        );
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E141 contract JSON");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec!["E141-play", "E141-major-improvement-space"]
        );
    }

    #[test]
    fn e141_is_collected_and_registered_for_worker_events() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(verified_band_a_cards().iter().any(|card| card.id == ID));
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E141 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("E141 must be registered in the default registry");
        assert_eq!(
            registry
                .get_by_external(ID)
                .expect("E141 must stay catalogued")
                .to_card_definition(),
            card_definition()
        );
        assert!(registry
            .event_candidates(EventKind::WorkerPlaced)
            .contains(&card_id));
    }

    /// `E141-major-improvement-space`: the owner using the Major Improvement
    /// space gains 1 vegetable; other spaces and other players' uses do not
    /// pay the owner anything.
    #[test]
    fn e141_major_improvement_use_gains_one_vegetable() {
        let set = e141_set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(ID.to_owned());
        let before = owner.supply.get(Good::Vegetable);

        let (players, pending) = dispatch(&set, &owner, 0, Space::MajorImprovement, &[], false);
        assert!(pending.is_none(), "the vegetable gain never pauses");
        assert_eq!(players[0].supply.get(Good::Vegetable), before + 1);

        let (players_other_space, _) = dispatch(&set, &owner, 0, Space::Forest, &[], false);
        assert_eq!(players_other_space[0].supply.get(Good::Vegetable), before);

        let (players_other_actor, _) =
            dispatch(&set, &owner, 1, Space::MajorImprovement, &[], false);
        assert_eq!(
            players_other_actor[0].supply.get(Good::Vegetable),
            before,
            "another player's Major Improvement use must not pay the owner"
        );
    }

    /// The Vegetable Seeds use offers the optional Major or Minor Improvement
    /// action through the shared deletable pending when a payable candidate
    /// exists, and stays silent when nothing is payable or pausing is not
    /// permitted.
    #[test]
    fn e141_vegetable_seeds_offers_optional_improvement_action() {
        let set = set_with_test_minor();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push(ID.to_owned());

        let (players, pending) = dispatch(
            &set,
            &owner,
            0,
            Space::VegetableSeeds,
            &["TESTMINOR"],
            true,
        );
        let pending = pending.expect("a payable hand minor must offer the grant");
        match &pending.kind {
            PendingKind::MajorOrMinorImprovementAction {
                source_card,
                options,
                trigger_space,
                declinable,
            } => {
                assert_eq!(source_card, ID);
                assert!(!options.is_empty());
                assert_eq!(*trigger_space, Space::VegetableSeeds);
                assert!(*declinable, "the printed Vegetable Seeds grant is optional");
            }
            other => panic!("expected MajorOrMinorImprovementAction, got {other:?}"),
        }
        assert_eq!(
            players[0].supply.get(Good::Vegetable),
            owner.supply.get(Good::Vegetable),
            "the Vegetable Seeds space pays no vegetable"
        );

        // No payable candidate (empty hand, empty market): resolve silently.
        let (_, no_candidate) = dispatch(&set, &owner, 0, Space::VegetableSeeds, &[], true);
        assert!(no_candidate.is_none());

        // Pause not permitted (headless dispatch): the optional offer is
        // declined without a pending.
        let (_, no_pause) = dispatch(
            &set,
            &owner,
            0,
            Space::VegetableSeeds,
            &["TESTMINOR"],
            false,
        );
        assert!(no_pause.is_none());

        // Another space never opens the offer.
        let (_, other_space) = dispatch(
            &set,
            &owner,
            0,
            Space::GrainSeeds,
            &["TESTMINOR"],
            true,
        );
        assert!(other_space.is_none());
    }
}
