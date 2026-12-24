// D096 家具調達人 (Furnisher) - per-card definition (Issue #3257).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed body (data/bga-card-base-ledger.csv row D096 `card_text`, the
// authoritative transcription the Issue names): on play, immediately gain 2
// wood; each time the owner builds a new room, they may afterwards play or
// build one improvement (major or minor) with its wood cost reduced by 1.
//
// Identity (ledger row + data/bga-card-specs/D096.json): occupation, no
// printed play cost (`play.cost` is `[]`), no prerequisite
// (`play.prerequisites` is `[]`), 0 printed points, `post_play =
// played_area`, eligible at 2, 3, and 4 players.
//
// Effect 0, the immediate gain, is the part the current typed vocabulary
// expresses exactly: `CardEffect::OnPlayGain { good: Wood, amount: 2 }`,
// dispatched by the ordinary on-play path (`cards::play` ->
// `apply_on_play_effects_at_round`, and the engine's play transaction), so a
// real Lessons play grants the wood and nothing else. The printed amount is
// not restated from memory: the tests cross-check it against the confirmed
// helper `hard_cluster_5_ops::d096_on_play_wood` and against
// `trigger_bonus_ops::apply_d096_furniture_procurer_on_play`, both of which
// already pin the same printed half.
//
// Effect 1, the continuing half, is deliberately NOT in `effects`. The
// printed rule is "after each new room built, may build a major improvement
// or play a minor improvement for 1 wood less", which needs three things the
// engine does not have (recorded in the spec's `review.unresolved_fields`,
// blocker class V04 in docs/needs-resolution-vocabulary-gap-summary.md):
//   - an after-room-construction trigger that fires once per room of a
//     multi-room build (BGA bug #51078, PlayAgricola id=6705);
//   - a granted `major_or_minor_improvement` action opened after that build
//     rather than after a worker-space use (the A095/B027 shapes are bound to
//     spaces and to the workshop list);
//   - an action-scoped 1-wood discount (`scope=this_granted_improvement`,
//     `requires_wood_in_cost=false`) on exactly that granted improvement.
// No existing variant expresses that shape, and the two nearest shortcuts are
// both wrong: `PassiveRule::ImprovementWoodDiscount(1)` is a permanent,
// player-wide discount (it would leak -1 wood onto every later improvement),
// and the card-independent `PendingKind::MajorOrMinorImprovementAction`
// grants cannot be armed from a room build. Approximating either way would
// make the card silently over- or under-grant in live games. Adding a new
// `CardEffect` variant plus its `src/card_events` dispatch is the V04
// vocabulary track (out of this card's file scope), so the printed half is
// held open here: D096 is recorded `in_progress` in the ledger and spec, the
// spec keeps `review.status: needs_resolution`, and the confirmed helpers
// stay available for that follow-up. The held-open boundary is asserted by
// the tests below so a later wiring cannot quietly keep the card at one
// effect.
//
// Registration: build.rs auto-collects this file into
// `all_per_card_definitions()`, which `verified_band_a_cards()` chains (D096
// is neither a C-deck id nor one of that chain's documented exact-id
// exclusions), so the definition reaches the default registry and the 2-4
// player deal pools exactly once. D096 was never listed in a band file, and
// this change adds none (band files are outside this Issue's scope).
//
// Spec: data/bga-card-specs/D096.json; contract:
// data/bga-card-tests/D096.json (case `D096-on-play-gain-wood-2` is the half
// implemented here; the four `after_room_construction` cases stay held open).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for D096 家具調達人 (Furnisher).
///
/// Occupation, no cost, no prerequisite, 0 printed points, played area. On
/// play the owner immediately gains 2 wood. The after-room-construction
/// improvement grant with its 1-wood discount is held open (see the file
/// header): it has no vocabulary yet, so it is not faked as a global
/// discount here.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D096".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::OnPlayGain {
            good: Good::Wood,
            amount: 2,
        }],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, can_play, card_set_for_game, default_registry, play,
        verified_band_a_cards, verified_band_d_cards, CardEffect, CardKind, CardSet,
        PostPlayDestination,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Good, Player, Space, Supply};

    const CARD: &str = "D096";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/D096.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/D096.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn d096_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![], "the occupation is free to play");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![CardEffect::OnPlayGain {
                good: Good::Wood,
                amount: 2,
            }],
            "the immediate printed gain is the wired half"
        );

        // The printed amount is cross-checked against the confirmed helpers
        // instead of being restated from memory: the same 2 wood that the
        // helper functions document and apply.
        assert_eq!(crate::hard_cluster_5_ops::d096_on_play_wood(), 2);
        let mut helper_supply = Supply::default();
        assert_eq!(
            crate::trigger_bonus_ops::apply_d096_furniture_procurer_on_play(&mut helper_supply),
            2
        );
        assert_eq!(helper_supply.get(Good::Wood), 2);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D096 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "家具調達人");
        assert_eq!(spec["identity"]["name_en"], "Furnisher");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        // Spec effect 0 is exactly the implemented half.
        let on_play = &spec["effects"][0];
        assert_eq!(on_play["trigger"], "on_play");
        assert_eq!(on_play["optional"], false);
        assert_eq!(on_play["frequency"], "once_per_play");
        assert_eq!(on_play["steps"][0]["operation"], "gain_resource");
        assert_eq!(on_play["steps"][0]["params"]["good"], "wood");
        assert_eq!(on_play["steps"][0]["params"]["amount"], 2);

        // Spec effect 1 is the held-open half: recorded in the spec, absent
        // from `effects` on purpose (see the file header), and still listed
        // as unresolved.
        let after_room = &spec["effects"][1];
        assert_eq!(after_room["trigger"], "after_room_construction");
        assert_eq!(after_room["optional"], true);
        assert_eq!(
            after_room["steps"][0]["params"]["action"],
            "major_or_minor_improvement"
        );
        assert_eq!(after_room["steps"][0]["params"]["per_room_built"], true);
        assert_eq!(after_room["steps"][1]["params"]["good"], "wood");
        assert_eq!(after_room["steps"][1]["params"]["amount"], 1);
        assert_eq!(
            after_room["steps"][1]["params"]["requires_wood_in_cost"],
            false
        );
        assert_eq!(spec["review"]["status"], "needs_resolution");
        assert_eq!(spec["review"]["implementation_status"], "in_progress");

        let contract: serde_json::Value = serde_json::from_str(TESTS).expect("D096 contract");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test case ids")
            .iter()
            .map(|id| id.as_str().expect("case id"))
            .collect();
        assert_eq!(cases, spec_ids, "spec ids must match the contract");
        assert_eq!(
            cases,
            vec![
                "D096-on-play-gain-wood-2",
                "D096-build-room-discount-minor-improvement",
                "D096-build-room-discount-major-improvement",
                "D096-build-room-improvement-without-wood-cost",
                "D096-build-multiple-rooms-triggers-per-room",
            ],
            "every printed contract case stays recorded"
        );
        // The Implemented case: on play the owner pays nothing and gains 2
        // wood from an empty stock.
        assert_eq!(contract["cases"][0]["setup"]["wood"], 0);
        assert_eq!(contract["cases"][0]["expected"]["play_allowed"], true);
        assert_eq!(contract["cases"][0]["expected"]["wood_delta"], 2);
    }

    #[test]
    fn d096_room_build_half_stays_held_open() {
        // The definition carries the wired on-play gain only. If a later
        // change wires the after-room-construction grant it must also add a
        // `CardEffect` for it here and drop the spec's unresolved entry; the
        // assertions fail until both sides move together.
        let definition = card_definition();
        assert_eq!(
            definition.effects.len(),
            1,
            "the continuing after-room-construction half is not approximated"
        );
        assert!(
            !definition.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::Passive {
                    rule: crate::cards::PassiveRule::ImprovementWoodDiscount(_)
                }
            )),
            "a permanent improvement discount would leak onto unrelated plays"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("D096 spec JSON");
        let unresolved = spec["review"]["unresolved_fields"]
            .as_array()
            .expect("unresolved_fields");
        assert_eq!(unresolved.len(), 1);
        let entry = unresolved[0].as_str().expect("unresolved entry");
        assert!(
            entry.contains("V04"),
            "the held-open half is tracked under the V04 blocker"
        );
        assert!(
            entry.contains("after_room_construction"),
            "the unresolved entry names the printed trigger"
        );

        // The confirmed discount amount and its per-room multiplicity are
        // already pinned by the helper layer waiting for that wiring.
        assert_eq!(crate::hard_cluster_5_ops::d096_improvement_wood_discount(true), 1);
        assert_eq!(
            crate::hard_cluster_5_ops::d096_improvement_wood_discount(false),
            0
        );
        let grant = crate::trigger_bonus_ops::d096_improvement_grants_after_room_build(2);
        assert_eq!(grant.improvement_plays_offered, 2, "one play per new room");
        assert_eq!(grant.wood_discount_per_improvement, 1);
    }

    // ---------------- auto-collection / registration ----------------

    #[test]
    fn d096_is_collected_and_registered_once_in_the_game_pools() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // exactly one D096 reaches the default registry and every deal pool.
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1
        );
        assert_eq!(
            all_per_card_definitions()
                .into_iter()
                .find(|card| card.id == CARD)
                .expect("D096 in the per-card collector"),
            card_definition()
        );
        assert_eq!(
            verified_band_a_cards()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "the band-A per-card chain carries D096 exactly once"
        );
        assert!(
            !verified_band_d_cards().iter().any(|card| card.id == CARD),
            "no band-D literal duplicates this definition site"
        );

        let registry = default_registry();
        let entry = registry
            .get_by_external(CARD)
            .expect("D096 in the default registry");
        use crate::card_pool::Eligibility;
        assert_eq!(entry.review.eligible_at_2, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_3, Eligibility::Yes);
        assert_eq!(entry.review.eligible_at_4, Eligibility::Yes);
        assert_eq!(
            entry.to_card_definition(),
            card_definition(),
            "the registry keeps the printed definition"
        );
        for players in 2..=4usize {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .unwrap_or_else(|| panic!("D096 must join the {players}-player pool"));
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    // ---------------- play path ----------------

    #[test]
    fn d096_plays_for_free_and_gains_two_wood() {
        let definition = card_definition();
        let set = CardSet {
            definitions: vec![definition.clone()],
        };
        let mut player = Player::new(0, 0);
        assert!(can_play(&set, &definition, &player, 1, 0));
        assert_eq!(player.supply.get(Good::Wood), 0);

        let mut hand = vec![CARD.to_owned()];
        play(
            &set,
            &mut hand,
            &mut player,
            CARD,
            CardKind::Occupation,
            1,
            0,
        )
        .expect("playing D096 succeeds");
        assert!(hand.is_empty());
        assert_eq!(player.played_cards, vec![CARD]);
        assert_eq!(player.card_points, 0, "no printed points");
        assert_eq!(
            player.supply.get(Good::Wood),
            2,
            "on play the owner gains exactly 2 wood"
        );
    }

    /// A two-player game whose seat 0 holds D096 plus a full 7-occupation /
    /// 7-minor hand, so the card can be played through the real Lessons
    /// action (the B119 production-path fixture shape).
    fn game_with_d096_in_hand() -> Game {
        let mut set = crate::cards::verified_basic_card_set(2).expect("verified 2-player set");
        assert!(
            set.definition(CARD).is_none(),
            "the basic preset must not already carry D096"
        );
        set.definitions.push(card_definition());
        let mut hand0: Vec<String> = vec![CARD.to_owned()];
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand0.len() < 7 && card.id != CARD {
                hand0.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement && hand0.len() < 14 {
                hand0.push(card.id.clone());
            }
        }
        let mut hand1: Vec<String> = Vec::new();
        for card in &set.definitions {
            if card.kind == CardKind::MinorImprovement
                && hand1.len() < 7
                && !hand0.contains(&card.id)
            {
                hand1.push(card.id.clone());
            }
        }
        for card in &set.definitions {
            if card.kind == CardKind::Occupation && hand1.len() < 14 && !hand0.contains(&card.id) {
                hand1.push(card.id.clone());
            }
        }
        assert_eq!(hand0.len(), 14, "seat 0 needs a full hand");
        assert_eq!(hand1.len(), 14, "seat 1 needs a full hand");

        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3257,
                additional_action_space_enabled: false,
            },
            set,
            vec![hand0, hand1],
            0,
        )
        .expect("D096 scenario game setup")
    }

    #[test]
    fn d096_lessons_play_grants_exactly_two_wood_to_the_owner() {
        let mut game = game_with_d096_in_hand();
        let before_owner_wood = game.public.players[0].supply.wood;
        let before_opponent_wood = game.public.players[1].supply.wood;
        let before_owner_food = game.public.players[0].supply.food;

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: CARD.to_owned(),
            },
        })
        .expect("playing D096 at Lessons should succeed");

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.wood,
            before_owner_wood + 2,
            "the printed immediate wood lands through the engine"
        );
        assert_eq!(
            owner.supply.food, before_owner_food,
            "D096 has no printed cost and the first occupation is fee-free"
        );
        assert!(
            owner.played_cards.iter().any(|id| id == CARD),
            "D096 stays in the played area"
        );
        assert_eq!(
            game.public.players[1].supply.wood, before_opponent_wood,
            "only the owner gains the wood"
        );
    }
}
