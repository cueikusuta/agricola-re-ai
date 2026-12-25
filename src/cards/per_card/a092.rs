// A092 養父母 (Adoptive Parents) - per-card definition (Issue #3339).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (authoritative source: data/bga-card-base-ledger.csv row A092
// `card_text`):
//   「食料1を払えば、このラウンドで増えた新しい家族1人もアクションを行える。
//    その場合、新しい家族は新生児に含めない。」
// Pay 1 food so that one new family member added this round may also take an
// action this round; in that case the new member is not counted as a newborn
// (feeds for 2 food at harvest).
//
// Occupation, no play cost, no prerequisite, 0 printed points.
//
// The runtime effect itself (pay 1 food, clear one newborn, grant one extra
// permanent action this round) lives in `crate::worker_placement_t3_ops`
// (`a092_adopt_newborn`) and is exercised directly by the unit tests below.
// Wiring that helper into the family-growth trigger so it fires automatically
// during a round is the tracked engine foundation
// (`allow_family_member_to_act`, recorded in the spec JSON's
// `review.unresolved_fields`); this per-card file registers the definition and
// pins the effect contract without rewriting that shared foundation.
//
// Source cross-check (recorded in docs/rule-decisions.md and spec references):
// - Lookout Revised Edition Rules p.3 (A092 text): official PDF
// - Agricola Revised Edition Unofficial Compendium v4.1 (A092 entry)
// - BGA bug report #48234 (same-round offspring activation timing)
//
// Spec: data/bga-card-specs/A092.json; contract cases:
// data/bga-card-tests/A092.json (`A092-normal`, `A092-not-triggered`,
// `A092-boundary`, `A092-timing-contract-pending`).

use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for A092 養父母 (Adoptive Parents).
///
/// Occupation, no cost, no prerequisite, 0 printed points. The card's runtime
/// effect is `a092_adopt_newborn` (pay 1 food so a newborn gained this round
/// can act and is no longer a newborn); it is not yet bound to the
/// family-growth trigger, so the definition carries no engine `effects`.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A092".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, CardKind, PostPlayDestination,
    };
    use crate::model::{Good, Player};
    use crate::worker_placement_ops::PlayerWorkerPool;
    use crate::worker_placement_t3_ops::a092_adopt_newborn;

    const CARD: &str = "A092";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A092.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A092.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a092_definition_matches_the_printed_card_and_spec() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert!(definition.cost.is_empty(), "no play cost");
        assert_eq!(definition.points, 0, "no printed points");
        assert_eq!(definition.use_limit, None, "no per-game use limit");
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert!(
            definition.effects.is_empty(),
            "the runtime effect is the a092_adopt_newborn helper, not an engine effect variant"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A092 spec JSON");
        assert_eq!(spec["card_id"], CARD);
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_ja"], "養父母");
        assert_eq!(spec["play"]["action"], "occupation");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert!(spec["effects"].is_null(), "spec records no engine effects");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A092 contract");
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
        for required in [
            "A092-normal",
            "A092-not-triggered",
            "A092-boundary",
            "A092-timing-contract-pending",
        ] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    // Issue #3339 completion condition: the definition is auto-collected by
    // build.rs and registered exactly once.
    #[test]
    fn a092_is_collected_exactly_once_by_the_per_card_registry() {
        assert_eq!(
            all_per_card_definitions()
                .iter()
                .filter(|card| card.id == CARD)
                .count(),
            1,
            "build.rs collects the per-card file exactly once"
        );
    }

    #[test]
    fn a092_is_collected_into_the_game_card_set() {
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A092 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::Occupation);
            assert!(card.cost.is_empty());
            assert_eq!(card.points, 0);
        }
    }

    // ---------------- a092_adopt_newborn effect contract ----------------

    fn newborn_player(food: u32, newborns: u8) -> (Player, PlayerWorkerPool) {
        let mut player = Player::new(0, food);
        player.newborns = newborns;
        let pool = PlayerWorkerPool::new(player.family);
        (player, pool)
    }

    #[test]
    fn a092_adopt_newborn_pays_food_clears_newborn_grants_extra_action() {
        let (mut player, mut pool) = newborn_player(2, 1);
        assert!(a092_adopt_newborn(&mut player, &mut pool).is_ok());
        assert_eq!(
            player.supply.get(Good::Food),
            1,
            "paying 1 food leaves 1 food"
        );
        assert_eq!(player.newborns, 0, "the new member is no longer a newborn");
        assert_eq!(
            pool.remaining_permanent_this_round,
            3,
            "the new member gains one extra action this round (2 family + 1)"
        );
    }

    #[test]
    fn a092_adopt_newborn_requires_a_newborn() {
        let (mut player, mut pool) = newborn_player(2, 0);
        let err = a092_adopt_newborn(&mut player, &mut pool).unwrap_err();
        assert!(err.contains("newborn"), "no newborn gained this round: {err}");
        assert_eq!(
            player.supply.get(Good::Food),
            2,
            "no food is charged without a newborn"
        );
    }

    #[test]
    fn a092_adopt_newborn_requires_food() {
        let (mut player, mut pool) = newborn_player(0, 1);
        let err = a092_adopt_newborn(&mut player, &mut pool).unwrap_err();
        assert!(
            err.contains("insufficient"),
            "paying 1 food with no food must fail: {err}"
        );
        assert_eq!(player.newborns, 1, "failed payment leaves newborn status intact");
        assert_eq!(
            pool.remaining_permanent_this_round,
            2,
            "failed payment grants no extra action"
        );
    }
}
