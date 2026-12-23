// A072 石灰肥料 (Calcium Fertilizers) - per-card definition (Issue #2831, wave 1a).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{CardDefinition, CardEffect, CardKind, CardRequirement, PostPlayDestination};
use crate::model::Space;

/// Returns the CardDefinition for A072 石灰肥料 (Calcium Fertilizers).
///
/// Minor improvement, no cost, 0 printed points (ledger
/// `data/bga-card-base-ledger.csv` row A072; printed body:
/// 「累積スペース「石切り場」を使うたびに、農作物1種類だけ植えてある畑に
/// 同じものを1つずつ追加で増やす。」). Each time the owner uses the Quarry
/// accumulation space (Western or Eastern Quarry), every field planted with a
/// single crop type gains 1 more of that crop.
///
/// Printed-text reading of the target fields (the wave-1a open point): the
/// condition is 「農作物**1種類**だけ植えてある畑」 — a crop-TYPE count
/// (1種類), not a token count, so a field holding several tokens of one crop
/// still qualifies and every planted field gains 1 of its own kind. The
/// engine's `Tile::Field` holds exactly one crop type, which makes the
/// target set every planted field (`remaining >= 1`) that is not already at
/// the field stack cap (3 grain / 2 vegetables, the `validate_state`
/// "invalid grain/vegetable stack" invariant); a mixed-type field
/// (the contract boundary case) is unreachable in this model. This resolves
/// the spec's `scope: planted_fields` + `same_type: true` + contract
/// A072-normal (grain amount 2 -> delta 1), and it is the opposite predicate
/// of C008 植物性肥料's `OnPlayAddGoodToSingleRemainingFields`, which is the
/// "exactly 1 remaining token" reading.
///
/// The spec's play prerequisite `field_count = 0` (ledger column
/// 「畑タイルなし」) means no physical farmyard field tiles at play time.
/// Card fields are not farmyard tiles. The ledger keeps
/// `implementation_status: not_started` for this
/// wave and the spec JSON must match the ledger
/// (`scripts/validate_bga_card_specs.py`), so the status flip is left to the
/// batch step that owns the ledger CSV.
///
/// Spec: data/bga-card-specs/A072.json, test contract:
/// data/bga-card-tests/A072.json. The per-field crop logic lives in
/// `crate::field_crop_ops::apply_a072_lime_fertilizer`, wired through the
/// `AfterWorkerSpaceAddCropToSingleCropTypeFields` vocabulary.
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "A072".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::ExactFieldCount(0),
            },
            CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields {
                spaces: vec![Space::WesternQuarry, Space::EasternQuarry],
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        card_set_for_game, verified_basic_card_set, CardEffect, CardKind, CardRequirement,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, RoundCard, Space, Tile};

    const CARD: &str = "A072";
    const SPEC: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-specs/A072.json"
    ));
    const TESTS: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/A072.json"
    ));

    // ---------------- definition / spec / contract ----------------

    #[test]
    fn a072_definition_matches_the_printed_spec_and_contract() {
        let definition = card_definition();
        assert_eq!(definition.id, CARD);
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert!(definition.cost.is_empty(), "A072 costs nothing");
        assert_eq!(definition.points, 0);
        assert!(definition.use_limit.is_none());
        assert_eq!(
            definition.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        match definition.effects.as_slice() {
            [CardEffect::Prerequisite {
                rule: CardRequirement::ExactFieldCount(0),
            }, CardEffect::AfterWorkerSpaceAddCropToSingleCropTypeFields { spaces }] => {
                assert_eq!(
                    spaces,
                    &vec![Space::WesternQuarry, Space::EasternQuarry],
                    "the trigger spaces are the two Quarry accumulation spaces"
                );
            }
            other => panic!("unexpected A072 effects: {other:?}"),
        }

        let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A072 spec JSON");
        assert_eq!(spec["identity"]["kind"], "minor_improvement");
        assert_eq!(spec["identity"]["name_ja"], "石灰肥料");
        assert_eq!(spec["identity"]["name_en"], "Calcium Fertilizers");
        assert_eq!(spec["play"]["action"], "minor_improvement");
        assert_eq!(spec["play"]["cost"], serde_json::json!([]));
        assert_eq!(spec["play"]["printed_points"], 0);
        // 畑タイルなし = exactly zero physical field tiles.
        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{ "predicate": "field_count", "params": { "n": 0 } }])
        );
        let effect = &spec["effects"][0];
        assert_eq!(effect["trigger"], "after_worker_space");
        assert_eq!(
            effect["conditions"][0]["predicate"], "worker_space_used",
            "the effect fires on Quarry accumulation-space uses only"
        );
        assert_eq!(
            effect["conditions"][0]["params"]["spaces"],
            serde_json::json!(["western_quarry", "eastern_quarry"])
        );
        let step = &effect["steps"][0];
        assert_eq!(step["operation"], "other");
        assert_eq!(step["target"], "owner");
        assert_eq!(
            step["params"]["kind"],
            "add_good_to_single_crop_type_fields"
        );
        assert_eq!(step["params"]["same_type"], true);
        assert_eq!(step["params"]["amount_per_field"], 1);
        assert_eq!(step["params"]["scope"], "planted_fields");
        assert_eq!(effect["optional"], false, "the growth is not optional");
        assert_eq!(effect["frequency"], "every_use");
        assert_eq!(spec["post_play"]["destination"], "played_area");
        for players in ["2", "3", "4"] {
            assert_eq!(spec["bga"]["eligibility"][players], "yes");
        }

        let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A072 contract");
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
        for required in ["A072-normal", "A072-not-triggered", "A072-boundary"] {
            assert!(contract.contains(&required), "{required} must stay");
        }
    }

    #[test]
    fn a072_is_collected_into_the_game_card_set() {
        // build.rs collects src/cards/per_card/*.rs into
        // all_per_card_definitions(), which verified_band_a_cards() chains:
        // the registered game set must therefore contain A072 at every count.
        for players in 2..=4 {
            let set = card_set_for_game(players, true);
            let card = set
                .definition(CARD)
                .expect("A072 must join the collected per-card pool");
            assert_eq!(card.kind, CardKind::MinorImprovement);
            assert!(card.cost.is_empty());
            assert_eq!(card.effects, card_definition().effects);
        }
    }

    #[test]
    fn a072_play_requires_no_physical_field_tiles_in_an_ordinary_game() {
        let set = card_set_for_game(2, true);
        let mut hands = vec![vec![CARD.to_owned()], vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != CARD);
            for (seat, hand) in hands.iter_mut().enumerate() {
                let already = usize::from(seat == 0 && kind == CardKind::MinorImprovement);
                hand.extend(pool.by_ref().take(7 - already).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 72,
            additional_action_space_enabled: false,
        };
        let game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            set.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let play = Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: CARD.to_owned(),
            },
        };
        let mut legal = game.clone();
        legal.apply(play.clone()).unwrap();
        assert!(legal.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        let replay = Game::replay_with_setup_and_start_player(
            config,
            set,
            Some(hands),
            Some(0),
            &legal.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, legal.public);

        let mut blocked = game;
        blocked
            .apply(Action {
                space: Space::Farmland,
                detail: Detail::Plow { cell: 2 },
            })
            .unwrap();
        blocked
            .apply(Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            })
            .unwrap();
        assert_eq!(blocked.public.players[0].farm_fields(), 1);
        let before = blocked.public.clone();
        let events = blocked.log.events.len();
        assert!(blocked.apply(play).is_err());
        assert_eq!(blocked.public, before, "invalid placement changes nothing");
        assert_eq!(blocked.log.events.len(), events);
        assert!(blocked.cards.hands[0].iter().any(|id| id == CARD));
    }

    // ---------------- real-engine behaviour ----------------

    /// A two-player game with A072 already played in front of seat 0, the
    /// round cards through the Eastern Quarry revealed (round 11, the D055
    /// pattern), and the target quarry seeded with 1 stone so the space's own
    /// grant is visible. Revealing exactly the first 11 round cards keeps
    /// `game.validate()` exact: `revealed.len() == round`, and the hidden deck
    /// retains precisely the 3 still-unrevealed rounds (no duplicate/missing).
    fn game_with_a072() -> Game {
        let mut set = verified_basic_card_set(2).expect("two-player base set");
        set.definitions.push(card_definition());
        let config = Config {
            players: 2,
            seed: 72,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("game setup");
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|id| id != CARD);
        }
        game.cards.undealt.retain(|id| id != CARD);
        game.public.players[0].played_cards.push(CARD.to_owned());
        for round_card in [
            RoundCard::MajorImprovement,
            RoundCard::Fencing,
            RoundCard::GrainUtilization,
            RoundCard::SheepMarket,
            RoundCard::FamilyGrowthWithRoom,
            RoundCard::HouseRedevelopment,
            RoundCard::WesternQuarry,
            RoundCard::VegetableSeeds,
            RoundCard::PigMarket,
            RoundCard::CattleMarket,
            RoundCard::EasternQuarry,
        ] {
            if !game.public.revealed.contains(&round_card) {
                game.public.revealed.push(round_card);
            }
        }
        // The Eastern Quarry is only placeable once its round card is
        // revealed, and `game.validate()` demands `revealed.len() == round`
        // plus an exact revealed/hidden partition of the 14 round cards, so
        // drop the now-revealed cards out of the hidden deck.
        let revealed = game.public.revealed.clone();
        game.hidden_round_deck
            .retain(|card| !revealed.contains(card));
        game.public.round = 11;
        game.public.accumulations.insert(Space::WesternQuarry, 1);
        game
    }

    fn set_field(game: &mut Game, seat: usize, cell: usize, crop: Option<Crop>, remaining: u8) {
        game.public.players[seat].farm[cell].tile = Tile::Field { crop, remaining };
    }

    fn use_space(game: &mut Game, seat: usize, space: Space) {
        game.public.workers_placed[seat] = 0;
        game.public.active_player = seat;
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("the placement must be legal");
    }

    fn assert_field(game: &Game, seat: usize, cell: usize, crop: Option<Crop>, remaining: u8) {
        assert_eq!(
            game.public.players[seat].farm[cell].tile,
            Tile::Field { crop, remaining },
            "seat {seat} cell {cell}"
        );
    }

    // Contract A072-normal: the quarry use grows every planted field by 1 of
    // its own crop (the two-token grain field included), leaves the empty
    // field alone, and the space's own stone grant still lands first.
    #[test]
    fn a072_normal_contract_every_planted_field_grows_on_quarry_use() {
        let mut game = game_with_a072();
        set_field(&mut game, 0, 2, Some(Crop::Grain), 2);
        set_field(&mut game, 0, 3, Some(Crop::Vegetable), 1);
        set_field(&mut game, 0, 4, None, 0);
        let stone_before = game.public.players[0].supply.stone;

        use_space(&mut game, 0, Space::WesternQuarry);

        let owner = &game.public.players[0];
        assert_eq!(
            owner.supply.stone,
            stone_before + 1,
            "the quarry's own stone grant is unchanged"
        );
        assert_field(&game, 0, 2, Some(Crop::Grain), 3);
        assert_field(&game, 0, 3, Some(Crop::Vegetable), 2);
        assert_field(&game, 0, 4, None, 0);
        game.validate().expect("state stays valid after the use");
    }

    // Contract A072-not-triggered: a non-Quarry accumulation use grows nothing.
    #[test]
    fn a072_not_triggered_contract_clay_pit_does_not_grow_fields() {
        let mut game = game_with_a072();
        game.public.accumulations.insert(Space::ClayPit, 1);
        set_field(&mut game, 0, 2, Some(Crop::Grain), 2);

        use_space(&mut game, 0, Space::ClayPit);

        assert_field(&game, 0, 2, Some(Crop::Grain), 2);
    }

    // The growth targets the card owner only; an opponent's planted field is
    // untouched by the owner's quarry use, and the Eastern Quarry triggers the
    // same way as the Western one.
    #[test]
    fn a072_grows_only_the_owner_fields_and_fires_on_both_quarries() {
        let mut game = game_with_a072();
        set_field(&mut game, 0, 2, Some(Crop::Grain), 1);
        set_field(&mut game, 1, 2, Some(Crop::Vegetable), 1);

        use_space(&mut game, 0, Space::WesternQuarry);
        assert_field(&game, 0, 2, Some(Crop::Grain), 2);
        assert_field(&game, 1, 2, Some(Crop::Vegetable), 1);

        game.public.accumulations.insert(Space::EasternQuarry, 1);
        set_field(&mut game, 0, 2, Some(Crop::Grain), 1);
        use_space(&mut game, 0, Space::EasternQuarry);
        assert_field(&game, 0, 2, Some(Crop::Grain), 2);
        assert_field(&game, 1, 2, Some(Crop::Vegetable), 1);
    }

    // The field stack cap (3 grain / 2 vegetables) bounds the growth: a field
    // already at its capacity does not gain a fourth grain token (which
    // `game.validate()` would reject as "invalid grain stack"), while a field
    // below the cap still grows on the same use.
    #[test]
    fn a072_quarry_use_keeps_fields_at_the_field_stack_cap_valid() {
        let mut game = game_with_a072();
        set_field(&mut game, 0, 2, Some(Crop::Grain), 3);
        set_field(&mut game, 0, 3, Some(Crop::Grain), 2);

        use_space(&mut game, 0, Space::WesternQuarry);

        assert_field(&game, 0, 2, Some(Crop::Grain), 3);
        assert_field(&game, 0, 3, Some(Crop::Grain), 3);
        game.validate().expect("state stays valid after the use");
    }
}
