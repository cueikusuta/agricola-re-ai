// E164 山の耕作者 (Mountain Plowman) - per-card definition (Issue #3739).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!\`) fail with E0753.
//
// Ledger row E164 (data/bga-card-base-ledger.csv, card_text):
//   畑を耕すたびに、耕した畑1につき羊1を得る。
// Spec: data/bga-card-specs/E164.json. The printed text is read as one sheep
// per field tile plowed, every time the owner plows at least one tile, by any
// plow source (Farmland/Cultivation actions, card plows and round-space
// plows). A field gained without plowing (RoundSpaceFieldDelivery, e.g. a
// card that merely counts as a field) never triggers it. Sheep are placed
// through the derived auto-placement vocabulary and may return to supply
// when the farm has no room, per the normal animal-acquisition rules.
//
// The grain is gated in
// `crate::field_sow_occ_ops::settle_field_gains`, which runs at every field
// placement boundary: it fires only when the gainer owns E164 and the
// placement source `is_plow()`, granting one sheep per physical field tile
// newly placed in that event. The definition itself carries no passive
// vocabulary effect (its trigger lives in the field-gain settlement), the
// same pattern as E156 粘土坑所有者.
use crate::cards::{CardDefinition, CardKind, PostPlayDestination};

/// Returns the CardDefinition for E164 山の耕作者 (Mountain Plowman).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "E164".to_owned(),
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
    use crate::cards::{all_per_card_definitions, card_set_for_game, CardKind, PostPlayDestination};
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Space};
    use crate::pending::Transition;

    const ID: &str = "E164";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/E164.json"
    ));
    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/E164.json"
    ));

    fn config(players: usize, seed: u64, additional: bool) -> Config {
        Config {
            seed,
            additional_action_space_enabled: additional,
            players,
        }
    }

    /// Owned E164 for the active player; sheep counts start at
    /// the model's empty farm state so deltas read cleanly.
    fn game_with_e164(cfg: Config) -> Game {
        let players = cfg.players;
        let mut game = Game::with_cards(cfg, card_set_for_game(players, true))
            .expect("valid card-enabled game");
        let seat = game.public.active_player;
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != ID);
        }
        game.cards.undealt.retain(|id| id != ID);
        game.public.players[seat].played_cards.push(ID.to_string());
        game
    }

    #[test]
    fn e164_definition_matches_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, ID);
        assert_eq!(definition.kind, CardKind::Occupation);
        assert_eq!(definition.cost, vec![] as Vec<(Good, u32)>);
        assert_eq!(definition.points, 0);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("E164 spec JSON");
        assert_eq!(spec["identity"]["kind"], "occupation");
        assert_eq!(spec["identity"]["name_en"], "Mountain Plowman");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["post_play"]["destination"], "played_area");
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_field_plowed");
        assert_eq!(effect["steps"][0]["params"]["good"], "sheep");
        assert_eq!(
            spec["review"]["unresolved_fields"],
            serde_json::json!([])
        );

        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("E164 contract JSON");
        let case_ids: Vec<&str> = contract["cases"]
            .as_array()
            .expect("contract cases")
            .iter()
            .map(|case| case["id"].as_str().expect("case id"))
            .collect();
        assert_eq!(
            case_ids,
            vec![
                "E164-one",
                "E164-three",
                "E164-none",
                "E164-non-plow-field-excluded"
            ]
        );
        assert_eq!(contract["cases"][0]["expected"]["sheep_delta"], 1);
        assert_eq!(contract["cases"][1]["expected"]["sheep_delta"], 3);
        assert_eq!(contract["cases"][2]["expected"]["sheep_delta"], 0);
        assert_eq!(contract["cases"][3]["expected"]["sheep_delta"], 0);
        let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
            .as_array()
            .expect("spec test_case_ids")
            .iter()
            .map(|id| id.as_str().expect("spec case id"))
            .collect();
        assert_eq!(case_ids, spec_ids, "spec ids must match the contract");
    }

    #[test]
    fn e164_is_collected_exactly_once_and_dealt() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "E164 is dealt at {players} players"
            );
        }
    }

    /// Contract E164-one: one Farmland plow grants exactly one sheep.
    /// The farm starts empty of animals, so the derived plan keeps the sheep
    /// in the pet slot.
    #[test]
    fn e164_one_plow_grants_one_sheep() {
        let mut game = game_with_e164(config(2, 0xE164, false));
        let seat = game.public.active_player;
        let before = game.public.players[seat].animal_count(Animal::Sheep);

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 1 },
            })
            .expect("Farmland plow must be legal");
        assert_eq!(tr, Transition::Completed);
        assert_eq!(
            game.public.players[seat].animal_count(Animal::Sheep) - before,
            1,
            "one plowed field grants one sheep"
        );
        assert_eq!(game.public.players[seat].fields(), 1);
    }

    /// Contract E164-three: count newly plowed tiles in a single settlement.
    #[test]
    fn e164_three_card_plows_grant_three_sheep() {
        use crate::field_sow_occ_ops::{settle_field_gains, FieldGainSource};

        let mut game = game_with_e164(config(2, 0xE164, false));
        let seat = game.public.active_player;
        let player = &mut game.public.players[seat];
        // Leave spare capacity so an extra sheep would also be observable.
        for cell in [12, 13, 14] {
            player.farm[cell].stable = true;
        }
        crate::engine::place_auto_fields(player, 1, true).expect("existing field");
        let before = player.clone();
        let cells = crate::engine::place_auto_fields(player, 3, true).expect("three new fields");
        settle_field_gains(&mut game, &before, FieldGainSource::CardPlow, &cells)
            .expect("settle the entire plow once");

        let after = &game.public.players[seat];
        assert_eq!(after.fields(), before.fields() + 3);
        assert_eq!(
            after.animal_count(Animal::Sheep),
            before.animal_count(Animal::Sheep) + 3
        );
    }

    /// Contract E164-none: a non-plow action (Fishing) grants no sheep.
    #[test]
    fn e164_non_plow_action_grants_no_sheep() {
        let mut game = game_with_e164(config(2, 0xE164, false));
        let seat = game.public.active_player;
        let before = game.public.players[seat].animal_count(Animal::Sheep);

        let tr = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("Fishing must be legal");
        assert_eq!(tr, Transition::Completed);
        assert_eq!(
            game.public.players[seat].animal_count(Animal::Sheep),
            before,
            "no field plowed, no sheep"
        );
    }

    /// Contract E164-non-plow-field-excluded: a field delivered without
    /// plowing never triggers the sheep grant, even though a physical tile
    /// appears on the farm.
    #[test]
    fn e164_non_plow_field_delivery_grants_no_sheep() {
        let mut game = game_with_e164(config(2, 0xE164, false));
        let seat = game.public.active_player;
        let sheep_before = game.public.players[seat].animal_count(Animal::Sheep);
        let fields_before = game.public.players[seat].fields();

        let before = game.public.players[seat].clone();
        crate::engine::plow_at(&mut game.public.players[seat], 1, true)
            .expect("a legal cell must accept the delivered field");
        crate::field_sow_occ_ops::settle_field_gains(
            &mut game,
            &before,
            crate::field_sow_occ_ops::FieldGainSource::RoundSpaceFieldDelivery,
            &[1],
        )
        .expect("settlement must succeed");

        assert_eq!(game.public.players[seat].fields(), fields_before + 1);
        assert_eq!(
            game.public.players[seat].animal_count(Animal::Sheep),
            sheep_before,
            "non-plow delivery must not grant a sheep"
        );
    }
}
