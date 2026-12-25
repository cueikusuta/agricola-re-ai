// C021 石の心臓 (Heart of Stone) - per-card definition (Issue #3592 batch).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.
//
// Printed text (ledger `card_text` in data/bga-card-base-ledger.csv, read in
// our own words): a minor improvement costing 4 food. Each time the stone
// quarry accumulation space is revealed, the owner with an empty room in
// their house may immediately take a Family Growth action without placing a
// person.
//
// Cost/prerequisite/points agree between the ledger row (food 4, no
// prerequisite, 0 printed points) and data/bga-card-specs/C021.json. The card
// stays in the owner's played area (spec post_play `played_area`).
//
// The whole effect rides one new tail variant shared with the grant_action
// batch: `CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed`, resolved
// in the round-start dispatch. The reveal check is the same reading A096 uses
// (`revealed_round_cards.last()` is the round card just revealed); the
// Quarry reveal rounds are WesternQuarry / EasternQuarry. The round-start
// dispatch has no player-decision channel and the printed effect is
// mandatory (`optional: false`), so the growth lands deterministically
// whenever a room is free (`rooms + extra_housing > family`, family below the
// 5-member cap) - the B089 family convention.
// Spec: data/bga-card-specs/C021.json. Test contract:
// data/bga-card-tests/C021.json (C021-normal / C021-no-room /
// C021-not-triggered).

use crate::cards::{CardDefinition, CardEffect, CardKind, PostPlayDestination};
use crate::model::Good;

/// Returns the CardDefinition for C021 石の心臓 (Heart of Stone).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C021".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 4)],
        points: 0,
        effects: vec![CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use crate::card_events::dispatch_start_round;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, verified_band_c_cards, CardEffect, CardKind,
        CardSet, CardState, PostPlayDestination,
    };
    use crate::model::{Player, RoundCard, Tile};
    use crate::registry::{build_default_registry, EventKind};

    use super::card_definition;

    const ID: &str = "C021";

    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/C021.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C021.json"
    ));

    fn c021_set() -> CardSet {
        CardSet {
            definitions: verified_band_c_cards(),
        }
    }

    /// A player whose played area holds C021 with `rooms` room tiles on the
    /// farm and `family` family members. The default farm starts with two
    /// rooms, so every cell is cleared first to make the room count exact.
    fn owner_with_rooms(rooms: usize, family: u8) -> Player {
        let mut player = Player::new(0, 0);
        player.played_cards.push(ID.to_owned());
        for cell in player.farm.iter_mut() {
            cell.tile = Tile::Empty;
        }
        for cell in player.farm.iter_mut().take(rooms) {
            cell.tile = Tile::Room;
        }
        player.family = family;
        player
    }

    /// Drive the round-start dispatcher with the given round-deck reveal
    /// order (its last entry is the round card just revealed).
    fn collect_round(set: &CardSet, player: &mut Player, round: u8, revealed: &[RoundCard]) {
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
            revealed,
        )
        .expect("the round-start dispatch resolves");
        assert!(pending.is_none(), "C021 never pauses for a decision");
        *player = players.into_iter().next().unwrap();
    }

    #[test]
    fn c021_definition_matches_spec_and_contract() {
        let card = card_definition();
        assert_eq!(card.id, ID);
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(crate::model::Good::Food, 4)]);
        assert_eq!(card.points, 0);
        assert!(card.use_limit.is_none());
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            card.effects,
            vec![CardEffect::StartRoundFamilyGrowthIfStoneSpaceRevealed]
        );
        assert_eq!(
            card.effects[0].public_tag(),
            "start_round_family_growth_if_stone_space_revealed"
        );

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("C021 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "石の心臓");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(
            spec["play"]["cost"],
            serde_json::json!([{ "good": "food", "amount": 4 }])
        );
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        assert_eq!(spec["effects"][0]["trigger"], "stone_accumulation_space_revealed");
        assert_eq!(
            spec["effects"][0]["steps"][0]["params"],
            serde_json::json!({ "action": "family_growth", "without_person": true })
        );
        assert_eq!(spec["review"]["status"], "bga_checked");
        assert_eq!(spec["review"]["unresolved_fields"], serde_json::json!([]));

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C021 contract JSON");
        let cases: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            cases,
            vec!["C021-normal", "C021-no-room", "C021-not-triggered"]
        );
    }

    #[test]
    fn c021_is_collected_and_registered_for_round_start() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        assert!(verified_band_c_cards().iter().any(|card| card.id == ID));
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "C021 must be dealt at {players} players"
            );
        }

        let registry = build_default_registry().expect("default registry must build");
        let card_id = registry
            .card_id(ID)
            .expect("C021 must be registered in the default registry");
        assert_eq!(
            registry
                .get_by_external(ID)
                .expect("C021 must stay catalogued")
                .to_card_definition(),
            card_definition()
        );
        assert!(registry
            .event_candidates(EventKind::RoundStart)
            .contains(&card_id));
    }

    /// `C021-normal`: a Quarry reveal with 3 rooms and 2 family members grows
    /// the family by 1 without moving or placing any worker.
    #[test]
    fn c021_normal_grows_family_on_quarry_reveal_with_free_room() {
        let set = c021_set();
        let mut owner = owner_with_rooms(3, 2);
        collect_round(&set, &mut owner, 8, &[RoundCard::WesternQuarry]);
        assert_eq!(owner.family, 3, "one family member is added");
        assert_eq!(owner.newborns, 1, "the newcomer is a newborn");

        // Eastern Quarry is the second stone accumulation space and triggers
        // the same growth.
        let mut second = owner_with_rooms(3, 2);
        collect_round(&set, &mut second, 10, &[RoundCard::EasternQuarry]);
        assert_eq!(second.family, 3);
    }

    /// `C021-no-room`: two rooms with two family members leave no free room,
    /// so the reveal grows nothing.
    #[test]
    fn c021_no_room_blocks_growth() {
        let set = c021_set();
        let mut owner = owner_with_rooms(2, 2);
        collect_round(&set, &mut owner, 8, &[RoundCard::WesternQuarry]);
        assert_eq!(owner.family, 2, "no free room blocks the growth");
        assert_eq!(owner.newborns, 0);
    }

    /// `C021-not-triggered`: a non-quarry round card reveal never fires the
    /// card even with a free room.
    #[test]
    fn c021_not_triggered_on_non_quarry_reveal() {
        let set = c021_set();
        let mut owner = owner_with_rooms(3, 2);
        collect_round(&set, &mut owner, 5, &[RoundCard::VegetableSeeds]);
        assert_eq!(owner.family, 2, "only the stone quarry reveal triggers C021");
        assert_eq!(owner.newborns, 0);
    }
}
