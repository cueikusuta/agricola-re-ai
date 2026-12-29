//! Unit tests extracted from `src/cards/band_d.rs`.
#[cfg(test)]
mod verified_band_d_tests {
    use super::super::super::*;
    use crate::engine::{Action, Detail};
    use crate::model::Config;
    use crate::Game;

    #[test]
    fn d075_normal_sow_and_harvest() {
        use crate::card_zones::{play_from_hand_in_round, CardMoveCtx};
        use crate::engine::{can_sow, card_field_sow_cell, sow, Plant};
        use crate::model::Crop;

        let card = crate::cards::card_definition("D075").unwrap();
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 1);
        assert!(matches!(
            card.effects.as_slice(),
            [CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(1)
            }]
        ));
        for count in [1, 2] {
            let mut game = Game::new(Config::default());
            game.replace_card_set(set());
            game.cards.hands[0] = vec!["D075".into()];
            let mut ctx = CardMoveCtx {
                cards: &mut game.cards,
                players: &mut game.public.players,
                improvement_market: &mut Vec::new(),
            };
            play_from_hand_in_round(&mut ctx, 0, "D075", 1).unwrap();
            let p = &mut game.public.players[0];
            assert_eq!(p.fields(), 1);
            assert_eq!(p.card_fields[0].empty_slots(), 2);
            p.supply.grain = 1;
            let grain = Plant {
                cell: card_field_sow_cell(0, 0),
                crop: Crop::Grain,
                extra: false,
            };
            assert!(sow(p, &[grain]).is_err());
            assert_eq!(p.supply.grain, 1);
            assert!(!can_sow(p));
            p.supply.wood = 2;
            assert!(Plant::wood(0).is_none());
            let first = card_field_sow_cell(0, 0);
            let wood = Plant::wood(first).unwrap();
            let json = serde_json::to_value(&wood).unwrap();
            assert_eq!(json["crop"], "wood");
            assert_eq!(json["cell"], first);
            assert_eq!(serde_json::from_value::<Plant>(json).unwrap(), wood);
            let mut preview = p.clone();
            assert!(sow(&mut preview, &[wood.clone(), wood]).is_err());
            p.supply.wood = count;
            assert!(can_sow(p));
            let cells = game.detail_hints(Space::GrainUtilization).sow_fields;
            assert_eq!(
                cells,
                vec![card_field_sow_cell(0, 0), card_field_sow_cell(0, 1)]
            );
            let plantings = cells
                .into_iter()
                .take(count as usize)
                .map(|cell| Plant::wood(cell).unwrap())
                .collect();
            let action = Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow { plantings, bake: 0 },
            };
            game.execute_work(0, &action).unwrap();
            assert_eq!(game.public.players[0].supply.wood, 0);
            for turn in 1..=3 {
                game.harvest_fields().unwrap();
                let p = &game.public.players[0];
                assert_eq!(p.supply.wood, turn * count);
                assert_eq!(p.total_card_field_goods(), (3 - turn) * count);
                assert_eq!(p.supply.grain, 1);
            }
            assert!(can_sow(&game.public.players[0]));
        }
    }

    #[test]
    fn d075_real_play_preserves_field_tile_scoring_and_replays_wood_sowing() {
        use crate::engine::{card_field_sow_cell, Plant};
        use crate::model::{Crop, Tile};
        use crate::sow_hooks::SowPayload;

        let cards = crate::cards::card_set_for_game(2, true);
        let named = ["D075", "B026", "A121"];
        let mut hands = vec![named.map(str::to_owned).to_vec(), vec![]];
        for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
            let mut pool = cards
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !named.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let count = match (seat, kind) {
                    (0, CardKind::MinorImprovement) => 5,
                    (0, CardKind::Occupation) => 6,
                    _ => 7,
                };
                hand.extend(pool.by_ref().take(count).map(|card| card.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards_and_hands_with_start_player(
            config.clone(),
            cards.clone(),
            hands.clone(),
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            game.apply(Action { space, detail }).unwrap();
        };
        for round in 1..=3 {
            assert_eq!(game.public.round, round);
            let source = if round == 3 {
                Space::GrainSeeds
            } else {
                Space::Forest
            };
            work(&mut game, 0, source, Detail::None);
            work(&mut game, 1, Space::ClayPit, Detail::None);
            let (space, detail) = match round {
                1 => (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "A121".into(),
                    },
                ),
                2 => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "D075".into(),
                    },
                ),
                _ => (
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B026".into(),
                    },
                ),
            };
            work(&mut game, 0, space, detail);
            work(&mut game, 1, Space::Fishing, Detail::None);
        }
        assert_eq!(game.public.round, 4);
        assert!(game.legal_spaces().contains(&Space::GrainUtilization));
        let owner = &game.public.players[0];
        let initial_wood = owner.supply.wood;
        let initial_food = owner.supply.food;
        assert_eq!(owner.supply.grain, 1);
        assert_eq!(owner.farm_fields(), 0);
        let slot = card_field_sow_cell(0, 0);
        let wood: Plant = serde_json::from_value(serde_json::json!({
            "cell": slot, "crop": "wood"
        }))
        .unwrap();
        let wood_sow = SowPayload::from_plantings(
            owner,
            Some(Space::GrainUtilization),
            true,
            std::slice::from_ref(&wood),
            &[],
        );
        assert_eq!(wood_sow.sown_field_count, 1);
        assert!(wood_sow.any_card_field_sown);
        assert_eq!(wood_sow.distinct_crop_types, 0, "wood is not a crop");
        let sow = |plantings| Detail::SowDetailed {
            plantings,
            baking: vec![],
        };

        let mut wood_only = game.clone();
        work(
            &mut wood_only,
            0,
            Space::GrainUtilization,
            sow(vec![wood.clone()]),
        );
        let owner = &wood_only.public.players[0];
        assert_eq!(owner.supply.food, initial_food);
        assert_eq!(owner.supply.wood, initial_wood - 1);
        assert_eq!(owner.supply.grain, 1);

        for fence_first in [false, true] {
            let mut fenced = game.clone();
            work(
                &mut fenced,
                0,
                Space::GrainUtilization,
                Detail::AgrarianFences {
                    pastures: vec![vec![6]],
                    occupancy: None,
                    plantings: vec![wood.clone()],
                    baking: vec![],
                    fence_first,
                },
            );
            let owner = &fenced.public.players[0];
            assert_eq!(owner.fences.len(), 4);
            assert_eq!(owner.supply.wood, initial_wood - 5);
            assert_eq!(owner.supply.food, initial_food);
            assert_eq!(owner.card_fields[0].slots[0].as_ref().unwrap().remaining, 3);
        }

        work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 2 });
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(
            &mut game,
            0,
            Space::GrainUtilization,
            sow(vec![
                wood,
                Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                },
            ]),
        );
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, initial_food);
        assert_eq!(owner.supply.grain, 0);
        assert_eq!(owner.supply.wood, initial_wood - 1);
        assert_eq!(owner.farm_fields(), 1);
        assert_eq!(owner.fields(), 2, "one farm tile and one card field");
        let score = crate::score::score(owner);
        assert_eq!(score.categories["fields"], -1, "only the farm tile scores");
        assert_eq!(
            owner.card_points, 1,
            "Wood Field's printed point is separate"
        );
        assert_eq!(
            owner.farm[2].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3
            }
        );
        assert_eq!(owner.card_fields[0].slots[0].as_ref().unwrap().remaining, 3);
        assert!(owner.card_fields[0].slots[1].is_none());

        work(&mut game, 1, Space::Fishing, Detail::None);
        assert_eq!(game.public.round, 5);
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.wood, initial_wood);
        assert_eq!(owner.card_fields[0].slots[0].as_ref().unwrap().remaining, 2);
        let replay = Game::replay_with_setup_and_start_player(
            config,
            cards,
            Some(hands),
            Some(0),
            &game.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, game.public);
    }

    fn set() -> CardSet {
        CardSet {
            definitions: verified_band_d_cards(),
        }
    }

    fn applied(id: &str, spaces: &[Space]) -> Player {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push(id.to_string());
        for &space in spaces {
            after_worker(&set, &mut p, space).unwrap();
        }
        p
    }

    /// D008 シダの胞子: the mandatory immediate grain sow cannot target a B068
    /// マメ畑 vegetable-only field. The automatic first-empty-field sow skips
    /// the restricted field when a real empty field exists, and the play is
    /// rejected up-front when the vegetable-only field is the only empty one
    /// (the m7 seeded-performance wave's "policy action MajorImprovement
    /// failed: grain on a vegetable-only field").
    #[test]
    fn d008_immediate_sow_skips_vegetable_only_field() {
        use crate::cards::{can_play_in_context, CardPlayContext};
        use crate::model::{Crop, Tile};

        let mut p = Player::new(0, 0);
        // A B068-style vegetable-only field: plowed, unplanted, grain-restricted.
        p.farm[0].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.vegetable_only_fields.insert(0);
        // A second, unrestricted empty field.
        p.farm[1].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p.supply.grain = 1;

        crate::cards::sow_first_empty_field(&mut p, Crop::Grain, 1).unwrap();
        assert!(
            matches!(
                p.farm[1].tile,
                Tile::Field {
                    crop: Some(Crop::Grain),
                    ..
                }
            ),
            "the unrestricted empty field receives the grain"
        );
        assert!(
            matches!(p.farm[0].tile, Tile::Field { crop: None, .. }),
            "the vegetable-only field must not receive grain"
        );
        assert_eq!(p.supply.grain, 0, "exactly the sown grain is paid");

        // With the vegetable-only field as the ONLY empty field, the mandatory
        // sow has no legal target: the card is not playable in this context
        // (mirroring the on-play plow executability gate).
        p.farm[1].tile = Tile::Empty;
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        p.farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        let set = crate::cards::CardSet {
            definitions: vec![crate::cards::card_definition("D008").unwrap()],
        };
        let card = set.definition("D008").unwrap();
        assert!(!can_play_in_context(
            &set,
            card,
            &p,
            CardPlayContext::without_board(1),
            0,
        ));
    }

    /// Verify the printed prerequisite, gain, and cost against the JSON.
    /// The separately tracked pass-left divergence remains unchanged.
    #[test]
    fn d005_spec_matches_prerequisite_gain_and_cost() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("D005.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/D005.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("D005 spec is valid JSON");
        assert_eq!(spec["card_id"], "D005");

        // コスト: 飯1（印刷本文の費用）。
        assert_eq!(spec["play"]["cost"][0]["good"], "food");
        assert_eq!(spec["play"]["cost"][0]["amount"], 1);
        assert_eq!(spec["play"]["printed_points"], 0);

        assert_eq!(
            spec["play"]["prerequisites"],
            serde_json::json!([{
                "predicate": "cultivated_fields_at_least",
                "params": {"n": 1}
            }])
        );

        // 発動条件・対象範囲: すぐに、自分の栽培中の畑の数だけレンガ1を得る。
        assert_eq!(spec["effects"][0]["trigger"], "on_play");
        let steps = spec["effects"][0]["steps"]
            .as_array()
            .expect("on-play steps");
        assert_eq!(steps.len(), 1, "single on-play step");
        assert_eq!(steps[0]["operation"], "gain_resource");
        assert_eq!(steps[0]["target"], "owner");
        assert_eq!(steps[0]["params"]["good"], "clay");
        let amount = &steps[0]["params"]["amount"];
        assert_eq!(amount["op"], "per");
        assert_eq!(amount["args"][1], 1, "1 clay per field");
        assert_eq!(amount["args"][0]["op"], "count");
        assert_eq!(amount["args"][0]["args"][0], "sown_field");

        // post_play: 仕様は左隣の手札へ（既知の差 F-03/U-3、下で定義側を固定）。
        assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");

        let set = set();
        let card = set.definition("D005").expect("D005 is in the band D pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Food, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            card.effects.iter().any(|effect| matches!(
                effect,
                CardEffect::OnPlayGainPerCount {
                    count_kind: CountKind::SownFields,
                    good: Good::Clay,
                    amount: 1,
                }
            )),
            "on play: 1 clay per own sown field"
        );
        assert_eq!(card.effects.len(), 2);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumSownFields(1)
            }
        )));
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea,
            "unchanged known gap (audit F-03/U-3): the printed card passes left"
        );
    }

    /// D017 ドリル鍬 (Drill Harrow): minor improvement, 1 wood, 0 points,
    /// no prerequisite; before each unconditional Sow the owner may pay
    /// 3 food to plow 1 field. The interactive before-sow behaviour
    /// (accept/decline, repeatable, <3 food, bake-only) is covered by
    /// `tests/plow_field_foundation.rs`; this pins the printed definition.
    #[test]
    fn d017_definition_before_unconditional_sow_plow_for_three_food() {
        let set = set();
        let card = set.definition("D017").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        assert!(matches!(
            &card.effects[0],
            CardEffect::PlowField {
                trigger: crate::cards::PlowFieldTrigger::BeforeUnconditionalSow,
                amount: 1,
                optional: true,
                once_per_game: false,
                cost: Some((Good::Food, 3)),
            }
        ));
    }

    // D015 definition and its single-card tests live in
    // src/cards/per_card/d015.rs (Issue #3551).

    /// D056 屠畜場 (Fatstock Stretcher): minor improvement, 1 wood, 0 points,
    /// no prerequisite; the printed grant is applied at the engine
    /// cooking-conversion sites (anytime cook, market-take cooking, harvest
    /// feeding) via `d_round_and_cooking_ops`, so the definition carries no
    /// vocabulary effect (same engine-level pattern as D014). Behaviour is
    /// covered by tests/d056_slaughterhouse.rs.
    #[test]
    fn d056_definition_is_a_one_wood_minor_with_engine_level_grant() {
        let set = set();
        let card = set.definition("D056").expect("D056 registered in band D");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(card.effects.is_empty());
        assert!(matches!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        ));
    }

    #[test]
    fn d105_food_per_clay_and_grain_per_stone_accumulations() {
        let p = applied(
            "D105",
            &[
                Space::ClayPit,
                Space::ClayPit,
                Space::WesternQuarry,
                Space::EasternQuarry,
                Space::Forest,
            ],
        );
        assert_eq!(p.supply.food, 2);
        assert_eq!(p.supply.grain, 2);
    }

    #[test]
    fn d105_hollow_grants_one_food_but_forest_does_not() {
        let p = applied("D105", &[Space::Hollow]);
        assert_eq!(p.supply.food, 1);
        assert_eq!(p.supply.grain, 0);
        let p = applied("D105", &[Space::Forest]);
        assert_eq!(p.supply.food, 0);
        assert_eq!(p.supply.grain, 0);
    }

    #[test]
    fn d109_wood_on_play_and_food_per_sow_space() {
        let set = set();
        let mut hand = vec!["D109".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D109", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.wood, 1);
        // Only Grain Utilization and Cultivation carry the sow action: 2 x 2.
        for space in [
            Space::GrainUtilization,
            Space::Cultivation,
            Space::Farmland,
            Space::GrainSeeds,
            Space::VegetableSeeds,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(p.supply.food, 4, "two sow spaces -> 2 x 2 food");
    }

    /// Boundary both ways on the engine helper the production after-worker scan
    /// uses: Grain Utilization and Cultivation pay 2 food each, while the
    /// take-only Grain Seeds / Vegetable Seeds and the plow-only Farmland pay
    /// nothing (contract D109-sow-action-food / D109-cultivation-food and the
    /// three `*-no-food` cases).
    #[test]
    fn d109_sow_spaces_fire_but_take_and_plow_spaces_do_not() {
        let set = set();
        for (space, expected_food) in [
            (Space::GrainUtilization, 2),
            (Space::Cultivation, 2),
            (Space::GrainSeeds, 0),
            (Space::VegetableSeeds, 0),
            (Space::Farmland, 0),
            (Space::DayLaborer, 0),
        ] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D109".into());
            after_worker(&set, &mut p, space).unwrap();
            assert_eq!(
                p.supply.food, expected_food,
                "{space:?} must grant {expected_food} food from D109"
            );
        }
    }

    /// The production dispatcher (`dispatch_after_worker`) must reach the same
    /// verdict as the helper: the effect fires for the owner's Grain
    /// Utilization and Cultivation uses, stays silent on Grain Seeds /
    /// Vegetable Seeds, and does not grant food when another player acts.
    #[test]
    fn d109_dispatcher_route_matches_the_helper_boundary() {
        use crate::card_events::dispatch_after_worker;
        use crate::cards::CardState;
        use crate::pending::PendingDecision;
        use std::collections::{BTreeMap, BTreeSet};

        fn dispatch(set: &CardSet, owner: &Player, actor: usize, space: Space) -> (Player, Player) {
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
            (players[0].clone(), players[1].clone())
        }

        let set = set();
        let mut owner = Player::new(0, 0);
        owner.played_cards.push("D109".into());
        let (owner_after, other_after) = dispatch(&set, &owner, 0, Space::GrainUtilization);
        assert_eq!(
            owner_after.supply.food, 2,
            "Grain Utilization carries the sow action"
        );
        assert_eq!(
            other_after.supply.food, 0,
            "only the card owner receives the D109 food"
        );
        assert_eq!(
            dispatch(&set, &owner, 0, Space::Cultivation).0.supply.food,
            2,
            "Cultivation carries the sow action"
        );
        assert_eq!(
            dispatch(&set, &owner, 0, Space::GrainSeeds).0.supply.food,
            0,
            "Grain Seeds is take-only and must not fire"
        );
        assert_eq!(
            dispatch(&set, &owner, 0, Space::VegetableSeeds)
                .0
                .supply
                .food,
            0,
            "Vegetable Seeds is take-only and must not fire"
        );
        let (owner_on_other_act, other_on_other_act) =
            dispatch(&set, &owner, 1, Space::GrainUtilization);
        assert_eq!(
            owner_on_other_act.supply.food, 0,
            "another player using Grain Utilization must not trigger D109 for the owner"
        );
        assert_eq!(
            other_on_other_act.supply.food, 0,
            "another player without D109 must not receive D109 food"
        );
    }

    #[test]
    fn d109_owner_receives_food_on_space_use_not_on_play() {
        let set = set();
        let mut hand = vec!["D109".to_string()];
        let mut owner_p = Player::new(0, 0);
        play(
            &set,
            &mut hand,
            &mut owner_p,
            "D109",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        assert!(
            !hand.iter().any(|c| c == "D109"),
            "D109 must leave the hand on play"
        );
        assert!(
            owner_p.played_cards.iter().any(|c| c == "D109"),
            "D109 must land in the played area"
        );
        assert_eq!(owner_p.supply.wood, 1);
        assert_eq!(
            owner_p.supply.food, 0,
            "D109 food must not be granted on play"
        );
        let mut other = Player::new(1, 0);
        after_worker(&set, &mut other, Space::GrainUtilization).unwrap();
        assert_eq!(
            other.supply.food, 0,
            "only the card owner receives the D109 food"
        );
        after_worker(&set, &mut owner_p, Space::GrainUtilization).unwrap();
        assert_eq!(owner_p.supply.food, 2);
    }

    #[test]
    // Index loops into `p.farm` mirror the farm-grid layout the test asserts on.
    #[allow(clippy::needless_range_loop)]
    fn d100_bonus_point_per_category_at_max_four() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D100".into());
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // fields 5 (=4 pts), pastures 4 (=4 pts), fenced stable x4 (=4 pts),
        // grain 8 (=4 pts) -> 4 categories.
        for cell in p.farm.iter_mut().skip(1).take(5) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        for i in 0..4 {
            p.pastures.push(crate::model::Pasture {
                id: i,
                cells: vec![10, 11],
                animal: None,
                quantity: 0,
            });
        }
        for (i, cell) in p.farm.iter_mut().enumerate().skip(10).take(4) {
            cell.stable = true;
            cell.tile = Tile::Pasture { id: (10 + i) as u8 };
        }
        for _ in 0..8 {
            p.supply.grain += 1;
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            4
        );
    }

    /// Test for D100 3-point boundary: categories at exactly 3 points should NOT
    /// count towards the bonus. This ensures a mutation of the threshold from 4 to 3
    /// would be detected.
    #[test]
    // Index loops into `p.farm` mirror the farm-grid layout the test asserts on.
    #[allow(clippy::needless_range_loop)]
    fn d100_three_point_categories_do_not_count() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D100".into());

        // Test fields boundary: 4 fields = 3 pts, 5 fields = 4 pts
        for cell in p.farm.iter_mut().skip(1).take(4) {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0,
            "D100 should give 0 bonus with 4 fields (3 pts)"
        );
        p.farm[5].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            1,
            "D100 should give 1 bonus with 5 fields (4 pts)"
        );

        // Reset and test pastures boundary: 3 pastures = 3 pts, 4 pastures = 4 pts
        let mut p2 = Player::new(0, 0);
        p2.played_cards.push("D100".into());
        for i in 0..3 {
            p2.pastures.push(crate::model::Pasture {
                id: i,
                cells: vec![(10 + i * 2) as usize, (11 + i * 2) as usize],
                animal: None,
                quantity: 0,
            });
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p2, 0)),
            0,
            "D100 should give 0 bonus with 3 pastures (3 pts)"
        );
        p2.pastures.push(crate::model::Pasture {
            id: 3,
            cells: vec![16, 17],
            animal: None,
            quantity: 0,
        });
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p2, 0)),
            1,
            "D100 should give 1 bonus with 4 pastures (4 pts)"
        );

        // Reset and test grain boundary: 6 grain = 3 pts, 8 grain = 4 pts
        let mut p3 = Player::new(0, 0);
        p3.played_cards.push("D100".into());
        for _ in 0..6 {
            p3.supply.grain += 1;
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p3, 0)),
            0,
            "D100 should give 0 bonus with 6 grain (3 pts)"
        );
        p3.supply.grain += 2; // Now 8 grain = 4 pts
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p3, 0)),
            1,
            "D100 should give 1 bonus with 8 grain (4 pts)"
        );

        // Reset and test fenced_stables boundary: 3 fenced stables = 3 pts, 4 = 4 pts
        let mut p4 = Player::new(0, 0);
        p4.played_cards.push("D100".into());
        for (i, cell) in p4.farm.iter_mut().enumerate().skip(10).take(3) {
            cell.stable = true;
            cell.tile = Tile::Pasture { id: (10 + i) as u8 };
        }
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p4, 0)),
            0,
            "D100 should give 0 bonus with 3 fenced stables (3 pts)"
        );
        p4.farm[13].stable = true;
        p4.farm[13].tile = Tile::Pasture { id: 23 };
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p4, 0)),
            1,
            "D100 should give 1 bonus with 4 fenced stables (4 pts)"
        );
    }

    #[test]
    fn d032_two_points_when_field_goods_snapshot_reaches_threshold() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D032".into());
        // No snapshot recorded (cardless or pre-harvest) -> no bonus.
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Boundary: 6 goods is below the printed threshold of 7.
        p.field_goods_before_final_harvest = Some(6);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Exactly 7 -> +2.
        p.field_goods_before_final_harvest = Some(7);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
        // 8 also qualifies.
        p.field_goods_before_final_harvest = Some(8);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
        // Snapshot is set at the end of the final harvest field phase.
        let mut game_snapshot = Player::new(0, 0);
        game_snapshot.played_cards.push("D032".into());
        game_snapshot.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 7,
        };
        let goods: u32 = game_snapshot
            .farm
            .iter()
            .map(|cell| match cell.tile {
                Tile::Field {
                    crop: Some(_),
                    remaining,
                } => remaining as u32,
                _ => 0,
            })
            .sum();
        game_snapshot.field_goods_before_final_harvest = Some(goods);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&game_snapshot, 0)),
            2
        );
    }

    #[test]
    fn d032_snapshot_captured_before_final_harvest_decrement() {
        // Regression test for PR #378 P1: the D032 snapshot must record the
        // goods standing in fields *before* the final-harvest field phase
        // decrements them, not the reduced count afterwards.
        use crate::model::{Config, Game};

        // Build a cardless game, advance to round 14 (final harvest), and
        // stand 3 grain fields with 3 crops each = 9 goods before harvest.
        let mut game = Game::new(Config::default());
        game.public.round = 14;
        let p = &mut game.public.players[0];
        p.played_cards.push("D032".into());
        for cell in &mut p.farm[1..=3] {
            cell.tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 3,
            };
        }

        game.harvest_fields().unwrap();

        // Borrow ends here; re-borrow immutably for assertions.
        let p = &game.public.players[0];

        // Capture happened before the decrement: 3 + 3 + 3 = 9.
        assert_eq!(p.field_goods_before_final_harvest, Some(9));
        // The fields were consumed by the harvest (remaining now 2 each).
        assert!(p.farm[1..=3]
            .iter()
            .all(|cell| matches!(cell.tile, Tile::Field { remaining: 2, .. })));

        // End-game scoring awards +2 once the pre-harvest snapshot reaches 7.
        let d032_set = CardSet {
            definitions: vec![CardDefinition {
                use_limit: None,
                id: "D032".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![(Good::Wood, 1)],
                points: 0,
                effects: vec![CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::FieldsGoodsBeforeFinalHarvest(7),
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            }],
        };
        assert_eq!(
            end_game_bonus(&d032_set, crate::score::ScoringInput::new(p, 0)),
            2
        );
    }

    #[test]
    fn d032_final_harvest_counts_goods_on_owners_card_fields() {
        use crate::card_field::{
            register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
        };
        use crate::model::{Config, Game};

        let card_set = set();
        for (round, farm_goods, expected_snapshot, expected_bonus) in
            [(13, 5, None, 0), (14, 4, Some(6), 0), (14, 5, Some(7), 2)]
        {
            let mut game = Game::new(Config::default());
            game.public.round = round;
            for (seat, player) in game.public.players.iter_mut().enumerate() {
                player.played_cards.push("D032".into());
                register_card_field(player, CardFieldSpec::vegetable_only("C070")).unwrap();
                resow_card_field_free(player, "C070", 0, CardFieldCrop::Vegetable).unwrap();
                if seat == 0 {
                    player.farm[2].tile = Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: 3,
                    };
                    player.farm[3].tile = Tile::Field {
                        crop: Some(Crop::Grain),
                        remaining: farm_goods - 3,
                    };
                    // Stock is deliberately above the scoring threshold, but it is not standing in fields.
                    player.supply.grain = 10;
                }
            }

            game.harvest_fields().unwrap();

            let owner = &game.public.players[0];
            assert_eq!(owner.field_goods_before_final_harvest, expected_snapshot);
            assert_eq!(owner.total_card_field_goods(), 1);
            assert_eq!(
                end_game_bonus(&card_set, crate::score::ScoringInput::new(owner, 0)),
                expected_bonus
            );
            let other = &game.public.players[1];
            assert_eq!(
                other.field_goods_before_final_harvest,
                (round == 14).then_some(2)
            );
            assert_eq!(
                end_game_bonus(&card_set, crate::score::ScoringInput::new(other, 0)),
                0
            );
        }
    }

    #[test]
    fn d032_cost_is_one_wood_and_absent_from_two_player_preset() {
        let set = set();
        let card = set.definition("D032").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        let preset = verified_basic_card_set(2).unwrap();
        assert!(preset.definition("D032").is_none());
    }

    #[test]
    fn d034_four_points_only_when_stone_rooms_exceed_family() {
        let set = set();
        // Same room count as family -> 0 (boundary: rooms == family).
        let mut p = Player::new(0, 0);
        p.played_cards.push("D034".into());
        p.house = House::Stone;
        assert_eq!(p.family, 2);
        assert_eq!(p.rooms(), 2);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Wood house with extra rooms never qualifies.
        p.farm[1].tile = Tile::Room;
        p.house = House::Wood;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Stone house, rooms 3 > family 2 -> +4.
        p.house = House::Stone;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            4
        );
        // Larger family catches up: 3 stone rooms vs 3 family -> 0.
        p.family = 3;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Rooms ahead again -> +4.
        p.farm[2].tile = Tile::Room;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            4
        );
    }

    #[test]
    fn d034_cost_is_wood_and_clay() {
        let set = set();
        let card = set.definition("D034").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Clay, 2)]);
        assert_eq!(card.points, 0);
    }

    #[test]
    fn d030_thresholds_two_five_eight_for_three_four_five_bottom_row_majors() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // A top-row major does not advance any threshold.
        p.improvements.push(Improvement::Well);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        for (major, bonus) in [
            (Improvement::ClayOven, 0),
            (Improvement::StoneOven, 0),
            (Improvement::Joinery, 2),
            (Improvement::Pottery, 5),
            (Improvement::Basketry, 8),
        ] {
            p.improvements.push(major);
            assert_eq!(
                end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
                bonus,
                "after {major:?}"
            );
        }
    }

    #[test]
    fn d030_less_than_three_bottom_row_majors_no_bonus() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // spec contract D030-less-than-three.
        p.improvements
            .extend([Improvement::Joinery, Improvement::Pottery]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
    }

    #[test]
    fn d030_bonus_counts_only_bottom_row_majors() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D030".into());
        // 3 bottom-row majors -> +2; adding five non-bottom-row majors
        // must not raise the count or the bonus.
        p.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
            Improvement::Fireplace2,
            Improvement::Fireplace3,
            Improvement::Hearth4,
            Improvement::Hearth5,
            Improvement::Well,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
        // Two bottom-row majors mixed with others stays below the threshold.
        let mut q = Player::new(0, 0);
        q.played_cards.push("D030".into());
        q.improvements.extend([
            Improvement::Joinery,
            Improvement::Basketry,
            Improvement::Fireplace2,
            Improvement::Well,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&q, 0)),
            0
        );
    }

    #[test]
    fn d030_cost_stone_one_three_occupations_and_printed_points_one() {
        let set = set();
        let card = set.definition("D030").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Stone, 1)]);
        // Printed points 1 live on the definition, separate from the
        // end-game bonus effect.
        assert_eq!(card.points, 1);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(3)
            }
        )));
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        // Two played occupations (D100/D105) cannot satisfy the 3-occupation
        // prerequisite even though the stone cost is affordable.
        p.played_cards.extend(["D100".into(), "D105".into()]);
        assert!(!can_play(&set, card, &p, 1, 0));
        // A third occupation (D109) opens the play.
        p.played_cards.push("D109".into());
        assert!(can_play(&set, card, &p, 1, 0));
        // Without the stone the cost alone blocks the play.
        p.supply.stone = 0;
        assert!(!can_play(&set, card, &p, 1, 0));
    }

    #[test]
    fn d030_printed_points_and_end_game_bonus_are_separate() {
        let set = set();
        let mut hand = vec!["D030".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.stone = 1;
        // Prerequisite unmet (2 occupations) -> play refuses.
        p.played_cards.extend(["D100".into(), "D105".into()]);
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "D030",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());
        // With the third occupation the play succeeds and adds the printed
        // point immediately; the end-game bonus is still computed separately.
        p.played_cards.push("D109".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "D030",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.card_points, 1);
        assert_eq!(p.supply.stone, 0, "cost stone 1 was paid");
        // No bottom-row major -> no bonus on top of the printed point.
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        // Three bottom-row majors -> +2 on top of the printed point.
        p.improvements.extend([
            Improvement::Joinery,
            Improvement::Pottery,
            Improvement::Basketry,
        ]);
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
        assert_eq!(
            p.card_points, 1,
            "bonus never joins the card-points counter"
        );
    }

    // ---------------- D071 植え替え (Replanting): post-field replant ----------------

    /// D071 植え替え (Replanting): minor improvement, no cost, no
    /// prerequisite, printed points 0. The replant itself is plan-driven via
    /// `FeedingPlan::d071_replants` (see `src/harvest.rs` and
    /// `field_crop_batch3_ops::apply_d071_replanting`), so the definition
    /// carries the `ReplantLastCropAfterHarvest` vocabulary effect and no
    /// automatic on-play behaviour. Not a traveling card (Issue #715): the
    /// official appendix restricts the pass-left move to per-deck cards
    /// 001-009, so the post-play destination stays PlayedArea.
    #[test]
    fn d071_definition_replant_last_crop_after_harvest() {
        let set = set();
        let card = set.definition("D071").unwrap();
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.effects.len(), 1);
        assert_eq!(card.effects[0], CardEffect::ReplantLastCropAfterHarvest);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn band_d_cards_are_absent_from_the_two_player_preset() {
        let preset = verified_basic_card_set(2).unwrap();
        for id in [
            "D100", "D105", "D109", "D032", "D034", "D038", "D065", "D030", "D007", "D071",
        ] {
            assert!(
                preset.definition(id).is_none(),
                "{id} must stay out of the A/B two-player preset"
            );
        }
    }

    // ---------------- D007 三つ又の矛 (Trident): round table + pass-left ----------------

    #[test]
    fn d007_definition_matches_the_bga_spec() {
        let set = set();
        let card = set.definition("D007").expect("D007 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        // The printed table is four exact-round entries plus the pass-left
        // zone-move metadata — no other effect shapes.
        let table: Vec<(u8, u32)> = card
            .effects
            .iter()
            .filter_map(|effect| match effect {
                CardEffect::OnPlayGainIfRound {
                    round,
                    good,
                    amount,
                } => {
                    assert_eq!(*good, Good::Food, "D007 grants food only");
                    Some((*round, *amount))
                }
                CardEffect::PostPlayPassLeft => None,
                other => panic!("unexpected D007 effect: {other:?}"),
            })
            .collect();
        assert_eq!(table, vec![(3, 3), (6, 4), (9, 5), (12, 6)]);
        assert_eq!(
            card.effects
                .iter()
                .filter(|effect| matches!(effect, CardEffect::PostPlayPassLeft))
                .count(),
            1
        );
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    }

    #[test]
    fn d007_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D007"),
            "D007 must be registered from verified_band_d_cards"
        );
    }

    /// Build a game with D007 in `d007_seat`'s hand at `round`, with enough
    /// wood to pay its cost and zero food so the exact table grant is visible.
    fn d007_engine_game(round: u8, players: usize, d007_seat: usize) -> (Game, CardSet) {
        assert!((2..=4).contains(&players));
        assert!(d007_seat < players);
        let mut definitions = Vec::new();
        if players == 2 {
            // The A/B preset is the verified two-player pool. The band C/E
            // pools carry 3+/4+ player-count guard runs (C142, ...) that
            // cannot project at two players - a raw catalog holding them is
            // rejected by both `CardSet::validate` (PR #368) and the
            // game-entry projection - so the two-player game builds on the
            // preset plus the band-D pool, the same shape as
            // `d007_full_game_with_pass_left_replays_identically`.
            definitions.extend(
                verified_basic_card_set(2)
                    .expect("verified basic card set")
                    .definitions,
            );
            definitions.extend(verified_band_d_cards());
        } else {
            definitions.extend(verified_scoring_cards(players));
            definitions.extend(verified_minor_worker_cards(players));
            definitions.extend(
                verified_immediate_resource_cards()
                    .into_iter()
                    .filter(|c| !c.id.starts_with('E') && !c.id.starts_with('D')),
            );
            definitions.extend(verified_worker_bonus_cards(players));
            definitions.extend(
                verified_round_and_harvest_cards()
                    .into_iter()
                    .filter(|c| c.id != "A145" && c.id != "A157"),
            );
            definitions.extend(verified_passive_cards());
            definitions.extend(verified_simple_occupations(players));
            definitions.extend(verified_extra_simple_cards());
            definitions.extend(verified_band_c_cards());
            definitions.extend(verified_band_d_cards());
            definitions.extend(verified_band_e_cards());
        }
        // Drop cards whose MinimumPlayers prerequisite exceeds `players` (e.g.
        // 4-player-only cards such as C161 in a 3-player fixture), matching the
        // convention in `band_c::production_definitions`.
        definitions.retain(|c| {
            !c.effects.iter().any(|e| {
                matches!(
                    e,
                    CardEffect::Prerequisite {
                        rule: CardRequirement::MinimumPlayers(min)
                    } if usize::from(*min) > players
                )
            })
        });
        definitions.sort_by(|a, b| a.id.cmp(&b.id));
        definitions.dedup_by(|a, b| a.id == b.id);
        let set = CardSet { definitions };
        // The raw catalog carries player-count guard runs (D035, C142, ...),
        // and `CardSet::validate` by design rejects an unprojected set
        // (PR #368: 人数投影を全ゲーム入口で固定). Every game entry projects
        // exactly once — the same projection the game constructors run
        // internally — so the helper validates the projected set.
        let set = set
            .projected_for_players(players)
            .expect("card set projects for the player count");
        set.validate(players).expect("card set validates");
        let config = Config {
            players,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let probe = Game::with_cards(config.clone(), set.clone()).expect("probe deal");
        let mut hands = probe.cards.hands.clone();
        let d007_source = hands
            .iter()
            .position(|hand| hand.iter().any(|id| id == "D007"));
        let seat0_minor = hands[0]
            .iter()
            .position(|id| {
                set.definition(id)
                    .is_some_and(|card| card.kind == CardKind::MinorImprovement)
            })
            .expect("seat 0 holds a minor improvement");
        // Keep the per-seat minor-improvement count stable while moving D007
        // first to seat 0, then to the requested owner.
        match d007_source {
            Some(0) => {}
            Some(seat) => {
                let displaced = hands[0].remove(seat0_minor);
                let at = hands[seat]
                    .iter()
                    .position(|id| id == "D007")
                    .expect("D007 sits in that seat");
                hands[seat][at] = displaced;
                hands[0].push("D007".into());
            }
            None => {
                hands[0].remove(seat0_minor);
                hands[0].push("D007".into());
            }
        }
        if d007_seat != 0 {
            let at0 = hands[0]
                .iter()
                .position(|id| id == "D007")
                .expect("D007 in seat 0");
            let minor_at_target = hands[d007_seat]
                .iter()
                .position(|id| {
                    set.definition(id)
                        .is_some_and(|card| card.kind == CardKind::MinorImprovement)
                })
                .expect("target seat holds a minor improvement");
            hands[0].remove(at0);
            let target_minor = hands[d007_seat].remove(minor_at_target);
            hands[d007_seat].push("D007".into());
            hands[0].push(target_minor);
        }
        let mut game =
            Game::with_cards_and_hands(config, set.clone(), hands).expect("explicit hands");
        while (game.public.revealed.len() as u8) < round {
            let card = game.hidden_round_deck.pop().expect("14 rounds only");
            game.public.revealed.push(card);
        }
        game.public.round = round;
        game.public.players[d007_seat].supply.set(Good::Wood, 1);
        game.public.players[d007_seat].supply.set(Good::Food, 0);
        (game, set)
    }

    fn play_d007_via_meeting_place(game: &mut Game) {
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D007".into(),
            },
        })
        .expect("MeetingPlace + PlayMinor D007");
    }

    #[test]
    fn d007_round_table_grants_the_printed_food() {
        // Spec cases D007-normal (round 3) and D007-round12 (round 12) plus the
        // 6/9 rows of the same printed table.
        for (round, food) in [(3u8, 3u32), (6, 4), (9, 5), (12, 6)] {
            let (mut game, _set) = d007_engine_game(round, 2, 0);
            play_d007_via_meeting_place(&mut game);
            assert_eq!(
                game.public.players[0].supply.food, food,
                "round {round} must grant the printed food amount exactly once"
            );
            assert_eq!(game.public.players[0].card_points, 0);
        }
    }

    #[test]
    fn d007_grants_nothing_outside_the_table_rounds() {
        // Spec case D007-not-triggered (round 4) plus every other off-table round.
        for round in [1u8, 2, 4, 5, 7, 8, 10, 11] {
            let (mut game, _set) = d007_engine_game(round, 2, 0);
            play_d007_via_meeting_place(&mut game);
            assert_eq!(
                game.public.players[0].supply.food, 0,
                "round {round} is outside the 3/6/9/12 table"
            );
        }
    }

    #[test]
    fn d007_passes_left_once_and_leaves_no_played_trace() {
        let (mut game, _set) = d007_engine_game(3, 2, 0);
        play_d007_via_meeting_place(&mut game);
        assert_eq!(
            game.cards.hands[1]
                .iter()
                .filter(|id| id.as_str() == "D007")
                .count(),
            1,
            "D007 must move to the left neighbour's hand"
        );
        assert!(!game.cards.hands[0].iter().any(|id| id == "D007"));
        assert!(
            !game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "D007"),
            "a pass-left card must not stay in played_area"
        );
        // The receiving neighbour can play it once from the new hand. In a
        // two-player game left wraps back to player 0.
        game.public.active_player = 1;
        game.public.players[1].supply.set(Good::Wood, 1);
        game.public.players[1].supply.set(Good::Food, 0);
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::PlayMinor {
                card_id: "D007".into(),
            },
        })
        .expect("MajorImprovement + PlayMinor D007 from the received hand");
        assert_eq!(game.public.players[1].supply.food, 3);
        assert!(game.cards.hands[0].iter().any(|id| id == "D007"));
        assert!(!game.public.players[1]
            .played_cards
            .iter()
            .any(|id| id == "D007"));
    }

    #[test]
    fn d007_does_not_refire_on_subsequent_actions() {
        let (mut game, _set) = d007_engine_game(3, 2, 0);
        play_d007_via_meeting_place(&mut game);
        game.public.active_player = 0;
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("DayLaborer");
        assert_eq!(
            game.public.players[0].supply.food, 5,
            "3 from D007 + 2 from DayLaborer, and nothing more"
        );
    }

    #[test]
    fn d007_full_game_with_pass_left_replays_identically() {
        let mut set = verified_basic_card_set(2).expect("verified basic card set");
        set.definitions.push(
            verified_band_d_cards()
                .into_iter()
                .find(|card| card.id == "D007")
                .expect("D007 in band D"),
        );
        let config = Config {
            players: 2,
            seed: 22,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config.clone(), set.clone()).expect("game");
        crate::policy::play_to_end(
            &mut game,
            &crate::evaluation::EvaluationPolicy,
            &crate::policy::SimpleDetails,
        )
        .expect("play to end");
        assert!(game.public.finished, "the pool game must finish");
        game.validate()
            .expect("in-game invariants hold across a pass-left");
        let replay = Game::replay_with_cards(config, set, &game.log.events)
            .expect("replay the recorded log");
        assert_eq!(
            replay.state_hash(),
            game.state_hash(),
            "the pass-left move and the round-table gain must replay identically"
        );
    }

    #[test]
    fn d007_passes_left_3p_non_wrap() {
        let owner = 1;
        let players = 3;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    #[test]
    fn d007_passes_left_3p_wrap() {
        let owner = 0;
        let players = 3;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    #[test]
    fn d007_passes_left_4p_non_wrap() {
        let owner = 3;
        let players = 4;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    #[test]
    fn d007_passes_left_4p_wrap() {
        let owner = 0;
        let players = 4;
        let (mut game, _set) = d007_engine_game(3, players, owner);
        game.public.active_player = owner;
        play_d007_via_meeting_place(&mut game);
        let left = (owner + 1) % players;
        assert_d007_moved_once_to(&game, owner, left, players);
        assert_eq!(game.public.players[owner].supply.food, 3);
    }

    fn assert_d007_moved_once_to(game: &Game, owner: usize, left: usize, players: usize) {
        let count_in = |seat: usize| {
            game.cards.hands[seat]
                .iter()
                .filter(|id| id.as_str() == "D007")
                .count()
        };
        assert_eq!(
            count_in(left),
            1,
            "D007 must move to left neighbour (p+1)%n = {left} exactly once"
        );
        assert!(
            !game.cards.hands[owner].iter().any(|id| id == "D007"),
            "D007 must not remain in owner's hand"
        );
        assert!(
            !game.public.players[owner]
                .played_cards
                .iter()
                .any(|id| id == "D007"),
            "a pass-left card must not stay in played_area"
        );
        for (seat, hand) in game.cards.hands.iter().enumerate().take(players) {
            if seat != left {
                assert!(
                    !hand.iter().any(|id| id == "D007"),
                    "D007 must not be misdelivered to seat {seat}"
                );
            }
        }
        game.validate()
            .expect("in-game invariants must hold across pass-left");
    }

    /// D065 spec parity (data/bga-card-specs/D065.json): cost wood 1, printed
    /// points 0, no prerequisites; the single harvest effect carries the
    /// printed threshold 2 and gain grain 1.
    #[test]
    fn d065_cost_and_effect_params_match_the_spec() {
        let card = set()
            .definition("D065")
            .expect("D065 in the band D pool")
            .clone();
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert!(
            !card
                .effects
                .iter()
                .any(|e| matches!(e, CardEffect::Prerequisite { .. })),
            "D065 prints no prerequisites"
        );
        assert!(matches!(
            card.effects.as_slice(),
            [CardEffect::HarvestFieldGainIfGrainHarvestedAtLeast {
                threshold: 2,
                good: Good::Grain,
                amount: 1,
            }]
        ));
        assert_eq!(
            card.effects[0].public_tag(),
            "harvest_field_gain_if_grain_harvested_at_least"
        );
    }

    /// D065 麦ふるい dispatcher contract (D065-normal / D065-boundary): the
    /// pre-harvest count is growing grain FIELDS (remaining >= 1), one grain
    /// per field — a single field with two remaining crops is still one field
    /// and yields one grain, so the printed "at least 2 grain" is NOT met.
    #[test]
    fn d065_grants_extra_grain_only_when_two_fields_are_sown_with_grain() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = set();
        let mut cards = CardState::default();
        let mut players = vec![Player::new(0, 0)];
        players[0].played_cards.push("D065".into());
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = 100;
        let mut card_uses = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;

        // D065-boundary: one growing grain field with 2 remaining crops yields
        // exactly one grain this phase, so the threshold of 2 is not met.
        players[0].farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 2,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            players[0].supply.grain, 0,
            "one growing grain field must not reach the printed threshold of 2"
        );

        // D065-normal: the second field makes this phase yield 2 grain, so the
        // card adds exactly 1 more (the dispatcher grants only the card bonus;
        // the field yield itself happens in harvest_fields afterwards).
        players[0].farm[3].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut cards,
            &mut players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &used_spaces,
            &BTreeMap::new(),
            &mut event_budget,
            &mut card_uses,
            &card_use_limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(players[0].supply.grain, 1, "two fields -> exactly +1 grain");
    }

    /// The legacy `harvest_field_rewards` differential path keeps the same
    /// pre-harvest equivalence: it also runs before crops are taken.
    #[test]
    fn d065_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D065".into());
        p.farm[2].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.grain, 0, "one field is below the threshold");
        p.farm[4].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        harvest_field_rewards(&set, &mut p).unwrap();
        assert_eq!(p.supply.grain, 1, "two fields -> exactly +1 grain");
    }

    #[test]
    fn d055_cost_points_and_effect_params_match_spec() {
        let card_set = set();
        let card = card_set
            .definitions
            .iter()
            .find(|c| c.id == "D055")
            .expect("D055");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1), (Good::Clay, 1)]);
        assert_eq!(card.points, 1);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::AfterWorkerGain {
                    space: Space::VegetableSeeds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::PigMarket,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::CattleMarket,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::EasternQuarry,
                    good: Good::Food,
                    amount: 1,
                },
            ]
        );

        let mut p = Player::new(0, 0);
        assert!(!can_play(&card_set, card, &p, 1, 0));
        p.supply.wood = 1;
        assert!(!can_play(&card_set, card, &p, 1, 0));
        p.supply.clay = 1;
        assert!(can_play(&card_set, card, &p, 1, 0));
    }

    fn d055_engine_game() -> Game {
        use crate::model::{Config, Game, RoundCard};

        let mut card_set = verified_basic_card_set(2).expect("verified basic card set");
        card_set.definitions.push(
            verified_band_d_cards()
                .into_iter()
                .find(|c| c.id == "D055")
                .expect("D055 in band D"),
        );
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
            .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "D055")
            .map(|c| c.id.clone())
            .take(13)
            .collect();
        assert_eq!(occs.len(), 14);
        assert_eq!(minors.len(), 13);

        let mut hand0 = Vec::with_capacity(14);
        hand0.extend(occs[0..7].iter().cloned());
        hand0.push("D055".to_owned());
        hand0.extend(minors[0..6].iter().cloned());

        let mut hand1 = Vec::with_capacity(14);
        hand1.extend(occs[7..14].iter().cloned());
        hand1.extend(minors[6..13].iter().cloned());

        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            card_set,
            vec![hand0, hand1],
            0,
        )
        .expect("explicit 7+7 hands");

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
        game.public.round = 11;
        game.public.active_player = 0;
        game.public.players[0].supply.set(Good::Wood, 1);
        game.public.players[0].supply.set(Good::Clay, 1);
        game.public.players[0].supply.set(Good::Food, 0);
        game
    }

    #[test]
    fn d055_grants_one_food_on_each_round_8_to_11_space() {
        use crate::engine::AnimalPlan;

        let mut game = d055_engine_game();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D055".into(),
            },
        })
        .expect("play D055 via MeetingPlace");
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D055"));
        assert_eq!(game.public.players[0].card_points, 1);
        // MeetingPlace grants no food in Revised Edition; D055 must not trigger on it.
        assert_eq!(game.public.players[0].supply.food, 0);

        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        game.public
            .animal_accumulations
            .insert(Space::CattleMarket, 1);
        game.public.accumulations.insert(Space::EasternQuarry, 1);

        for (space, detail) in [
            (Space::VegetableSeeds, Detail::None),
            (
                Space::PigMarket,
                Detail::Animals(AnimalPlan::discard_all(Animal::Boar, 1)),
            ),
            (
                Space::CattleMarket,
                Detail::Animals(AnimalPlan::discard_all(Animal::Cattle, 1)),
            ),
            (Space::EasternQuarry, Detail::None),
        ] {
            game.public.workers_placed[0] = 0;
            game.public.active_player = 0;
            let before = game.public.players[0].supply.food;
            game.apply(Action { space, detail })
                .expect("owner uses round 8-11 space");
            assert_eq!(
                game.public.players[0].supply.food,
                before + 1,
                "D055 must grant 1 additional food when owner uses {space:?}"
            );
        }
    }

    #[test]
    fn d055_does_not_trigger_outside_rounds_8_to_11_or_for_opponent() {
        use crate::engine::AnimalPlan;

        let mut game = d055_engine_game();
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D055".into(),
            },
        })
        .expect("play D055 via MeetingPlace");

        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        game.public.accumulations.insert(Space::WesternQuarry, 1);
        game.public.accumulations.insert(Space::Forest, 1);

        for (space, detail) in [
            (Space::Forest, Detail::None),
            (
                Space::SheepMarket,
                Detail::Animals(AnimalPlan::discard_all(Animal::Sheep, 1)),
            ),
            (Space::WesternQuarry, Detail::None),
        ] {
            game.public.workers_placed[0] = 0;
            game.public.active_player = 0;
            let before = game.public.players[0].supply.food;
            game.apply(Action { space, detail })
                .expect("owner uses non-R8-11 space");
            assert_eq!(
                game.public.players[0].supply.food, before,
                "D055 must not grant food on non-R8-11 space {space:?}"
            );
        }

        // Opponent using a round 8-11 space must not grant food to either player.
        let owner_before = game.public.players[0].supply.food;
        let opp_before = game.public.players[1].supply.food;
        game.public.workers_placed[1] = 0;
        game.public.active_player = 1;
        game.apply(Action {
            space: Space::VegetableSeeds,
            detail: Detail::None,
        })
        .expect("opponent uses VegetableSeeds");
        assert_eq!(game.public.players[0].supply.food, owner_before);
        assert_eq!(game.public.players[1].supply.food, opp_before);
    }

    #[test]
    fn d040_prerequisites_points_and_alternating_schedule() {
        use crate::card_events::{dispatch_play, dispatch_start_round};
        use crate::model::{Improvement, Pasture, RoundCard, RoundSpacePayload};
        use std::collections::{BTreeMap, BTreeSet};

        let mut set = set();
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: "OCC1".to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
        let def = set
            .definition("D040")
            .expect("D040 must be registered")
            .clone();
        assert_eq!(def.points, -1);
        assert!(def.cost.is_empty());
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);

        // Prerequisite checks: 2 fields + 1 occupation.
        let mut p_fail_fields = Player::new(0, 0);
        p_fail_fields.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p_fail_fields.played_cards.push("OCC1".into());
        assert!(!prerequisites_met(&set, &def, &p_fail_fields, 10));

        let mut p_fail_occ = Player::new(0, 0);
        p_fail_occ.farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        p_fail_occ.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert!(!prerequisites_met(&set, &def, &p_fail_occ, 10));

        let mut p = p_fail_occ;
        p.played_cards.push("OCC1".into());
        assert!(prerequisites_met(&set, &def, &p, 10));
        assert!(can_play(&set, &def, &p, 10, 0));

        // Add pasture capacity for 2 boars.
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: None,
            quantity: 0,
        });
        p.farm[10].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };

        // Play in round 10 -> schedules R11(Clay 1), R12(Boar 1), R13(Clay 1), R14(Boar 1).
        p.played_cards.push("D040".into());
        let mut players = vec![p, Player::new(1, 0)];
        let mut cards = CardState::default();
        let mut market: Vec<Improvement> = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        dispatch_play(
            &set,
            0,
            "D040",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            10,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();

        let scheduled: Vec<(u8, RoundSpacePayload)> = players[0]
            .round_space_deliveries
            .iter()
            .flat_map(|(r, entries)| entries.iter().map(move |e| (*r, e.payload)))
            .collect();
        assert_eq!(
            scheduled,
            vec![
                (
                    11,
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1
                    }
                ),
                (
                    12,
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1
                    }
                ),
                (
                    13,
                    RoundSpacePayload::Good {
                        good: Good::Clay,
                        amount: 1
                    }
                ),
                (
                    14,
                    RoundSpacePayload::Animal {
                        animal: Animal::Boar,
                        amount: 1
                    }
                ),
            ]
        );

        let mut accumulations = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let revealed = vec![RoundCard::MajorImprovement];
        for round in 11..=14 {
            dispatch_start_round(
                &set,
                &mut players,
                &mut cards,
                &mut market,
                &mut well,
                round,
                &used,
                &mut accumulations,
                &mut budget,
                &mut uses,
                &mut uses_game,
                &limits,
                &mut pending,
                &revealed,
            )
            .unwrap();
        }
        assert_eq!(players[0].supply.clay, 2);
        assert_eq!(players[0].animal_count(Animal::Boar), 2);
        assert!(players[0].round_space_deliveries.is_empty());

        // Playing in round 14 schedules nothing.
        let mut last_round_players = vec![Player::new(0, 0), Player::new(1, 0)];
        last_round_players[0].farm[2].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        last_round_players[0].farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        last_round_players[0].played_cards.push("OCC1".into());
        last_round_players[0].played_cards.push("D040".into());
        dispatch_play(
            &set,
            0,
            "D040",
            0,
            &mut cards,
            &mut last_round_players,
            &mut market,
            &mut well,
            14,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();
        assert!(last_round_players[0].round_space_deliveries.is_empty());
    }

    #[test]
    fn d041_prerequisites_cost_and_alternating_schedule() {
        use crate::card_events::{dispatch_play, dispatch_start_round};
        use crate::model::{Improvement, Pasture, RoundCard, RoundSpacePayload};
        use std::collections::{BTreeMap, BTreeSet};

        let mut set = set();
        for id in ["OCC1", "OCC2", "OCC3"] {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: PostPlayDestination::PlayedArea,
            });
        }
        let def = set
            .definition("D041")
            .expect("D041 must be registered")
            .clone();
        assert_eq!(def.points, 0);
        assert_eq!(def.cost, vec![(Good::Wood, 2)]);
        assert_eq!(def.post_play, PostPlayDestination::PlayedArea);

        // Prerequisite and cost checks: 3 occupations and 2 wood.
        let mut p = Player::new(0, 0);
        p.played_cards.push("OCC1".into());
        p.played_cards.push("OCC2".into());
        assert!(!prerequisites_met(&set, &def, &p, 10));
        p.played_cards.push("OCC3".into());
        assert!(prerequisites_met(&set, &def, &p, 10));
        assert!(!can_play(&set, &def, &p, 10, 0));
        p.supply.wood = 2;
        assert!(can_play(&set, &def, &p, 10, 0));

        // Add pasture capacity for 2 sheep.
        p.pastures.push(Pasture {
            id: 0,
            cells: vec![10, 11],
            animal: None,
            quantity: 0,
        });
        p.farm[10].tile = Tile::Pasture { id: 0 };
        p.farm[11].tile = Tile::Pasture { id: 0 };

        // Play in round 10 -> schedules R11(Food 1), R12(Sheep 1), R13(Food 1), R14(Sheep 1).
        p.played_cards.push("D041".into());
        let mut players = vec![p, Player::new(1, 0)];
        let mut cards = CardState::default();
        let mut market: Vec<Improvement> = vec![];
        let mut well = BTreeMap::new();
        let mut budget = 64;
        let mut uses = BTreeMap::new();
        let limits = BTreeMap::new();
        let mut pending = None;
        let used = BTreeSet::new();
        dispatch_play(
            &set,
            0,
            "D041",
            0,
            &mut cards,
            &mut players,
            &mut market,
            &mut well,
            10,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();

        let scheduled: Vec<(u8, RoundSpacePayload)> = players[0]
            .round_space_deliveries
            .iter()
            .flat_map(|(r, entries)| entries.iter().map(move |e| (*r, e.payload)))
            .collect();
        assert_eq!(
            scheduled,
            vec![
                (
                    11,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1
                    }
                ),
                (
                    12,
                    RoundSpacePayload::Animal {
                        animal: Animal::Sheep,
                        amount: 1
                    }
                ),
                (
                    13,
                    RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1
                    }
                ),
                (
                    14,
                    RoundSpacePayload::Animal {
                        animal: Animal::Sheep,
                        amount: 1
                    }
                ),
            ]
        );

        let mut accumulations = BTreeMap::new();
        let mut uses_game = BTreeMap::new();
        let revealed = vec![RoundCard::MajorImprovement];
        for round in 11..=14 {
            dispatch_start_round(
                &set,
                &mut players,
                &mut cards,
                &mut market,
                &mut well,
                round,
                &used,
                &mut accumulations,
                &mut budget,
                &mut uses,
                &mut uses_game,
                &limits,
                &mut pending,
                &revealed,
            )
            .unwrap();
        }
        assert_eq!(players[0].supply.food, 2);
        assert_eq!(players[0].animal_count(Animal::Sheep), 2);
        assert!(players[0].round_space_deliveries.is_empty());

        // Playing in round 14 schedules nothing.
        let mut last_round_players = vec![Player::new(0, 0), Player::new(1, 0)];
        last_round_players[0].played_cards.push("OCC1".into());
        last_round_players[0].played_cards.push("OCC2".into());
        last_round_players[0].played_cards.push("OCC3".into());
        last_round_players[0].played_cards.push("D041".into());
        dispatch_play(
            &set,
            0,
            "D041",
            0,
            &mut cards,
            &mut last_round_players,
            &mut market,
            &mut well,
            14,
            &used,
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();
        assert!(last_round_players[0].round_space_deliveries.is_empty());
    }

    #[test]
    fn d141_definition_has_grain_seeds_trigger() {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let card = set.definition("D141").expect("D141 missing from band_d");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(matches!(
            card.effects.last(),
            Some(CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            })
        ));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::OnPlayGain {
                good: Good::Grain,
                amount: 1
            }
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerGain {
                space: Space::GrainSeeds,
                good: Good::Grain,
                amount: 1
            }
        )));
    }

    #[test]
    fn d141_grants_grain_on_play_and_only_on_grain_seeds_space() {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let mut hand = vec!["D141".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D141", CardKind::Occupation, 1, 0)
            .expect("D141 should be playable");
        assert_eq!(p.supply.grain, 1, "D141 grants 1 grain on play");

        for space in [
            Space::GrainSeeds,
            Space::GrainUtilization,
            Space::Cultivation,
            Space::VegetableSeeds,
            Space::DayLaborer,
        ] {
            after_worker(&set, &mut p, space).unwrap();
        }
        assert_eq!(
            p.supply.grain, 2,
            "D141 grants +1 grain only on GrainSeeds (not Sow/Cultivation)"
        );
    }

    // ---------------- D038 搾乳台 (Milking Stool) ----------------

    #[test]
    fn d038_definition_matches_bga_spec() {
        let set = set();
        let card = set.definition("D038").expect("D038 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Wood, 1)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert_eq!(
            card.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::HarvestFieldGain {
                    rule: HarvestFieldRule::CattleThresholds,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::EndGameBonus {
                    rule: ScoreBonusRule::CattlePerTwo,
                },
            ]
        );
    }

    #[test]
    fn d038_legal_play_requires_two_occupations() {
        let set = set();
        let mut hand = vec!["D038".to_string()];
        let mut p = Player::new(0, 0);
        p.supply.wood = 1;

        // 0 occupations -> refused.
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "D038",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 1 occupation -> still refused.
        p.played_cards.push("D100".into());
        assert!(play(
            &set,
            &mut hand,
            &mut p,
            "D038",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .is_err());

        // 2 occupations -> succeeds and pays 1 wood.
        p.played_cards.push("D105".into());
        play(
            &set,
            &mut hand,
            &mut p,
            "D038",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        assert_eq!(p.supply.wood, 0);
        assert!(p.played_cards.iter().any(|id| id == "D038"));
    }

    #[test]
    fn d038_dispatcher_harvest_field_cattle_thresholds() {
        use crate::card_events::dispatch_harvest_field;
        use std::collections::BTreeMap;

        let set = set();
        let cases = [(0u32, 0u32), (1, 1), (2, 1), (3, 2), (4, 2), (5, 3), (6, 3)];
        for (cattle, expected_food) in cases {
            let mut cards = CardState::default();
            let mut players = vec![Player::new(0, 0)];
            players[0].played_cards.push("D038".into());
            if cattle > 0 {
                players[0].pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Cattle),
                    quantity: cattle,
                });
            }
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = 100;
            let mut card_uses = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;

            dispatch_harvest_field(
                &set,
                0,
                &mut cards,
                &mut players,
                &mut vec![],
                &mut BTreeMap::new(),
                4,
                &used_spaces,
                &BTreeMap::new(),
                &mut event_budget,
                &mut card_uses,
                &card_use_limits,
                &mut pending,
            )
            .unwrap();
            assert_eq!(
                players[0].supply.food, expected_food,
                "dispatcher harvest food mismatch for {cattle} cattle"
            );
        }
    }

    #[test]
    fn d038_legacy_harvest_field_rewards_match_the_dispatcher() {
        let set = set();
        for (cattle, expected_food) in [(0u32, 0u32), (1, 1), (3, 2), (5, 3)] {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D038".into());
            if cattle > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Cattle),
                    quantity: cattle,
                });
            }
            harvest_field_rewards(&set, &mut p).unwrap();
            assert_eq!(
                p.supply.food, expected_food,
                "legacy harvest food mismatch for {cattle} cattle"
            );
        }
    }

    #[test]
    fn d038_end_game_bonus_one_point_per_two_cattle() {
        let set = set();
        for (cattle, expected_bonus) in
            [(0u32, 0i32), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2), (6, 3)]
        {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D038".into());
            if cattle > 0 {
                p.pastures.push(crate::model::Pasture {
                    id: 1,
                    cells: vec![5, 6, 7],
                    animal: Some(Animal::Cattle),
                    quantity: cattle,
                });
            }
            assert_eq!(
                end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
                expected_bonus,
                "end-game bonus mismatch for {cattle} cattle"
            );
        }
    }

    #[test]
    fn d098_transactor_collects_only_building_resources_before_final_harvest() {
        let mut set = verified_basic_card_set(2).unwrap();
        for def in verified_band_d_cards() {
            if def.id == "D098" && set.definition("D098").is_none() {
                set.definitions.push(def);
            }
        }
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && c.id != "D098");
            for hand in &mut hands {
                for _ in 0..7 {
                    if let Some(c) = cards.next() {
                        hand.push(c.id.clone());
                    }
                }
            }
        }
        hands[0][0] = "D098".to_owned();
        let mut game = crate::model::Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 7,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.public.players[0].played_cards.push("D098".into());
        for p in &mut game.public.players {
            p.supply.food = 20;
        }
        game.public.accumulations.clear();
        game.public.accumulations.insert(Space::Forest, 3);
        game.public.accumulations.insert(Space::ClayPit, 2);
        game.public.accumulations.insert(Space::Fishing, 4);
        crate::accum_hetero_ops::place_good_on_space(
            &mut game.public,
            2,
            Space::GrainUtilization,
            Good::Stone,
            2,
            crate::accum_hetero_ops::ItemSource::GeneralSupply,
        )
        .unwrap();
        crate::accum_hetero_ops::place_good_on_space(
            &mut game.public,
            2,
            Space::GrainUtilization,
            Good::Grain,
            1,
            crate::accum_hetero_ops::ItemSource::GeneralSupply,
        )
        .unwrap();
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 2);

        let feeding = vec![
            crate::harvest::FeedingPlan::default(),
            crate::harvest::FeedingPlan::default(),
        ];
        let breeding = vec![
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
                e090_plows: 0,
            },
            crate::breeding::BreedingPlan {
                births: vec![],
                before_birth: None,
                e090_plows: 0,
            },
        ];

        // Round 4 harvest: D098 must NOT collect board goods yet.
        game.public.round = 4;
        game.run_harvest_from_stage(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            true,
        )
        .unwrap();
        assert_eq!(game.public.accumulations.get(&Space::Forest), Some(&3));
        assert_eq!(game.public.accumulations.get(&Space::ClayPit), Some(&2));
        assert_eq!(
            crate::accum_hetero_ops::good_on_space(
                &game.public,
                2,
                Space::GrainUtilization,
                Good::Grain
            ),
            1
        );

        let wood_before = game.public.players[0].supply.wood;
        let clay_before = game.public.players[0].supply.clay;
        let grain_before = game.public.players[0].supply.grain;
        let stone_before = game.public.players[0].supply.stone;

        // Overflow cannot partially remove goods from either board store.
        let mut saturated = game.search_clone();
        saturated.public.round = 14;
        saturated.public.players[0].supply.stone = u32::MAX;
        assert!(saturated
            .run_harvest_from_stage(
                crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
                &feeding,
                &breeding,
                None,
                true,
            )
            .is_err());
        assert_eq!(saturated.public.accumulations, game.public.accumulations);
        assert_eq!(
            saturated.public.space_extra_goods,
            game.public.space_extra_goods
        );
        assert_eq!(saturated.public.players[0].supply.wood, wood_before);
        assert_eq!(saturated.public.players[0].supply.stone, u32::MAX);

        // Both native and added building resources are taken; the grain,
        // fishing food, and animals remain on the board.
        game.public.round = 14;
        game.run_harvest_from_stage(
            crate::harvest_window_and_adjacency::HarvestSubStage::FieldPhase,
            &feeding,
            &breeding,
            None,
            true,
        )
        .unwrap();
        assert_eq!(game.public.players[0].supply.wood, wood_before + 3);
        assert_eq!(game.public.players[0].supply.clay, clay_before + 2);
        assert_eq!(game.public.players[0].supply.grain, grain_before);
        assert_eq!(game.public.players[0].supply.stone, stone_before + 2);
        assert_eq!(game.public.accumulations.get(&Space::Fishing), Some(&4));
        assert_eq!(
            game.public.space_extra_goods[&Space::GrainUtilization],
            std::collections::BTreeMap::from([(Good::Grain, 1)])
        );
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            Some(&2)
        );
    }

    #[test]
    fn d092_child_ombudsman_offers_family_growth_from_round_5_for_minus_2_points() {
        let mut set = verified_basic_card_set(2).expect("basic card set");
        for c in verified_band_d_cards() {
            if c.id == "D092" {
                set.definitions.push(c);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].to_vec());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].to_vec());
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 92,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .expect("init game");
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.round = 5;
        game.public.players[0].played_cards.push("D092".into());
        // Add a 3rd room so seat 0 has an empty room (family = 2, rooms = 3).
        game.public.players[0].farm[1].tile = crate::model::Tile::Room;

        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let mut headless = game.clone();
        headless
            .apply(action.clone())
            .expect("headless D092 declines growth");
        assert!(headless.pending.is_none());
        assert_eq!(headless.public.players[0].family, 2);
        assert_eq!(headless.public.players[0].bonus_points, 0);

        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails)
            .expect("DayLaborer pauses for D092");
        assert!(
            game.pending.is_some(),
            "D092 should pause with a pending decision"
        );

        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({ "confirmed": true }),
        })
        .expect("resolve D092 confirmed");
        assert_eq!(game.public.players[0].family, 3);
        assert_eq!(game.public.players[0].bonus_points, -2);
    }

    #[test]
    fn d092_child_ombudsman_does_not_trigger_before_round_5() {
        let mut set = verified_basic_card_set(2).expect("basic card set");
        for c in verified_band_d_cards() {
            if c.id == "D092" {
                set.definitions.push(c);
            }
        }
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(occs[..7].to_vec());
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(occs[7..14].to_vec());
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 93,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .expect("init game");
        game.public.start_player = 0;
        game.public.active_player = 0;
        game.public.round = 4;
        game.public.players[0].played_cards.push("D092".into());
        game.public.players[0].farm[1].tile = crate::model::Tile::Room;

        game.apply_with_plans(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("DayLaborer completes without D092 before round 5");
        assert!(game.pending.is_none());
        assert_eq!(game.public.players[0].family, 2);
        assert_eq!(game.public.players[0].bonus_points, 0);
    }

    #[test]
    fn d078_d047_d120_on_play_round_space_deliveries() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        for cid in ["D078", "D047", "D120"] {
            let def = verified_band_d_cards()
                .into_iter()
                .find(|c| c.id == cid)
                .unwrap();
            set.definitions.push(def);
        }
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "D078" | "D047" | "D120"));
        for i in 0..6 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("TEST_MI_{i}"),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        for i in 0..3 {
            set.definitions.push(CardDefinition {
                use_limit: None,
                id: format!("TEST_OCC_{i}"),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set
                .definitions
                .iter()
                .filter(|c| c.kind == kind && !c.id.starts_with("TEST_"));
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.cards.undealt.retain(|id| !id.starts_with("TEST_"));
        game.public.players[0].played_cards.extend(
            [
                "TEST_MI_0",
                "TEST_MI_1",
                "TEST_MI_2",
                "TEST_MI_3",
                "TEST_MI_4",
                "TEST_MI_5",
                "TEST_OCC_0",
                "TEST_OCC_1",
                "TEST_OCC_2",
            ]
            .iter()
            .map(|s| s.to_string()),
        );
        game.public.players[0].supply.stone = 1;
        game.public.players[0].supply.reed = 1;
        let food_before = game.public.players[0].supply.food;
        game.public.players[0].supply.food += 1;

        // Round 1: seat 0 plays D078 (free, +1 reed on R2..=R4) via MeetingPlace,
        // and D120 (+1 clay on R6..=R14) via Lessons.
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D078".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D120".into(),
            },
        })
        .unwrap();
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        // Round 2 start: D078 delivers +1 reed (was 1 -> 2), D120 has not started yet (0 clay).
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.reed, 2);
        assert_eq!(game.public.players[0].supply.clay, 0);

        // Round 2: seat 0 plays D047 (costs 1 stone + 1 reed, places 2 food on R3..=R14).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D047".into(),
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::DayLaborer, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        // Round 3 start: D078 delivers +1 reed (2-1+1=2), D047 delivers +2 food (+2 from DayLaborer = +4).
        assert_eq!(game.public.round, 3);
        assert_eq!(game.public.players[0].supply.reed, 2);
        assert_eq!(game.public.players[0].supply.food, food_before + 4);
    }

    #[test]
    fn d127_reachable_through_three_plus_registry() {
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let def = set
            .definition("D127")
            .expect("D127 must be in verified_band_d_three_plus_player_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
    }

    #[test]
    fn d127_hardworking_man_action_space_condition_and_combined_action() {
        use crate::anytime_free_action_ops::{
            apply_hardworking_man_action, hardworking_man_condition_met, HardworkingManError,
            RenovationHouseMaterial,
        };
        use crate::model::Supply;

        assert!(hardworking_man_condition_met(2, &[3, 4]));
        assert!(!hardworking_man_condition_met(2, &[2, 4]));
        assert!(!hardworking_man_condition_met(3, &[3, 3]));

        // Condition met: take Day Laborer (+2 food, no combos) + 1 Wood Room + Major Improvement (2 Clay).
        let mut supply = Supply::default();
        supply.set(Good::Wood, 5);
        supply.set(Good::Reed, 2);
        supply.set(Good::Clay, 2);
        let out = apply_hardworking_man_action(
            &mut supply,
            3,
            true,
            2,
            &[3, 4],
            RenovationHouseMaterial::Wood,
            1,
            Some(&[(Good::Clay, 2)]),
            false,
        )
        .expect("D127 combined action should succeed when all others have more rooms");
        assert_eq!(out.food_gained, 2);
        assert!(!out.triggers_day_laborer_combos);
        assert_eq!(out.rooms_built, 1);
        assert!(out.major_improvement_acquired);
        assert_eq!(supply.get(Good::Food), 2);
        assert_eq!(supply.get(Good::Wood), 0);
        assert_eq!(supply.get(Good::Reed), 0);
        assert_eq!(supply.get(Good::Clay), 0);

        // Rejects non-owner, 2-player, equal room counts, and minor improvements.
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                2,
                true,
                2,
                &[3],
                RenovationHouseMaterial::Wood,
                0,
                None,
                false,
            ),
            Err(HardworkingManError::InsufficientPlayerCount)
        );
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                3,
                false,
                2,
                &[3, 4],
                RenovationHouseMaterial::Wood,
                0,
                None,
                false,
            ),
            Err(HardworkingManError::OwnerOnlySpace)
        );
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                3,
                true,
                2,
                &[2, 4],
                RenovationHouseMaterial::Wood,
                0,
                None,
                false,
            ),
            Err(HardworkingManError::RoomCountConditionNotMet)
        );
        assert_eq!(
            apply_hardworking_man_action(
                &mut supply,
                3,
                true,
                2,
                &[3, 4],
                RenovationHouseMaterial::Wood,
                0,
                None,
                true,
            ),
            Err(HardworkingManError::MinorImprovementForbidden)
        );
    }

    #[test]
    fn d157_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D157"),
            "D157 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d033_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D033"),
            "D033 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d111_reachable_through_the_default_registry() {
        let registry = build_default_registry().expect("default registry");
        assert!(
            registry.iter().any(|c| c.external_id == "D111"),
            "D111 must be registered from verified_band_d_cards"
        );
    }

    #[test]
    fn d157_sole_five_people_cross_player_scoring() {
        let defs = verified_band_d_three_plus_player_cards();
        let mut p0 = Player::new(0, 0);
        let mut p1 = Player::new(1, 0);
        let mut p2 = Player::new(2, 0);
        p0.played_cards.push("D157".into());
        p0.family = 5;
        p1.family = 4;
        p2.family = 3;
        assert_eq!(
            crate::cards::compute_cross_player_end_game_bonuses(
                &crate::score::ScoringInput::with_uniform_hand_len(
                    &[p0.clone(), p1.clone(), p2.clone()],
                    0
                ),
                &defs
            ),
            vec![3, 0, 0]
        );
        // Another player also has 5 family members -> no bonus.
        p1.family = 5;
        assert_eq!(
            crate::cards::compute_cross_player_end_game_bonuses(
                &crate::score::ScoringInput::with_uniform_hand_len(&[p0, p1, p2], 0),
                &defs
            ),
            vec![0, 0, 0]
        );
    }

    #[test]
    fn d033_summer_house_stone_house_adjacent_unused_bonus() {
        let set = set();
        let mut p = Player::new(0, 0);
        p.played_cards.push("D033".into());
        // Default rooms at 0 (0,0) and 5 (0,1): orthogonal unused neighbors are 1, 6, 10 (3 cells).
        p.house = crate::model::House::Wood;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        p.house = crate::model::House::Clay;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            0
        );
        p.house = crate::model::House::Stone;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            6
        );

        // Stables and fields are not unused spaces.
        p.farm[1].stable = true;
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            4
        );
        p.farm[6].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        assert_eq!(
            end_game_bonus(&set, crate::score::ScoringInput::new(&p, 0)),
            2
        );
    }

    // D027's registry-reachability and retraining-swap tests live in
    // src/cards/per_card/d027.rs (Issue #3046); the definition moved out of this
    // band into that per-card file.

    #[test]
    fn d111_has_repeating_renovation_round_space_placement() {
        let set = set();
        let def = set.definition("D111").expect("D111 must exist");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert!(def.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterRenovationPlaceOnRoundSpacesRepeating {
                good: Good::Food,
                amount: 1,
                rounds: 6,
            }
        )));
        assert!(def
            .effects
            .iter()
            .any(|e| matches!(e, CardEffect::StartRoundCollectOwnRoundSpace)));
    }

    #[test]
    fn d014_reachable_through_the_default_registry() {
        let set = CardSet {
            definitions: verified_band_d_cards(),
        };
        let def = set
            .definition("D014")
            .expect("D014 must be in verified_band_d_cards");
        assert_eq!(def.kind, CardKind::MinorImprovement);
        assert_eq!(def.cost, vec![(Good::Wood, 1)]);
        assert_eq!(def.points, 0);
    }

    #[test]
    fn d014_hammer_crusher_pre_stone_renovation_and_optional_room_build() {
        use crate::anytime_free_action_ops::{
            apply_hammer_crusher_before_stone_renovation, RenovationError, RenovationHouseMaterial,
        };
        use crate::model::Supply;

        // Without extra room build: +2 clay and +1 reed gained before stone renovation pays the 1 reed cost.
        let mut supply = Supply::default();
        supply.set(Good::Stone, 2);
        let out = apply_hammer_crusher_before_stone_renovation(
            &mut supply,
            RenovationHouseMaterial::Clay,
            2,
            0,
        )
        .expect("Clay -> Stone without room build should succeed");
        assert_eq!(out.rooms_built, 0);
        assert_eq!(out.final_rooms, 2);
        assert_eq!(out.house, RenovationHouseMaterial::Stone);
        assert_eq!(supply.get(Good::Clay), 2);
        assert_eq!(supply.get(Good::Reed), 0);
        assert_eq!(supply.get(Good::Stone), 0);

        // With 1 extra clay room built before renovation: +2 clay and +1 reed help pay both room & renovation.
        let mut supply_with_room = Supply::default();
        supply_with_room.set(Good::Clay, 3);
        supply_with_room.set(Good::Reed, 2);
        supply_with_room.set(Good::Stone, 3);
        let out = apply_hammer_crusher_before_stone_renovation(
            &mut supply_with_room,
            RenovationHouseMaterial::Clay,
            2,
            1,
        )
        .expect("Clay -> Stone with 1 extra room should succeed");
        assert_eq!(out.rooms_built, 1);
        assert_eq!(out.final_rooms, 3);
        assert_eq!(supply_with_room.get(Good::Clay), 0);
        assert_eq!(supply_with_room.get(Good::Reed), 0);
        assert_eq!(supply_with_room.get(Good::Stone), 0);

        // Rejects non-Clay source house and preserves supply atomically on insufficient Stone.
        let mut wood_supply = Supply::default();
        wood_supply.set(Good::Stone, 2);
        assert_eq!(
            apply_hammer_crusher_before_stone_renovation(
                &mut wood_supply,
                RenovationHouseMaterial::Wood,
                2,
                0,
            ),
            Err(RenovationError::InvalidSourceMaterial(
                RenovationHouseMaterial::Wood
            ))
        );
        assert_eq!(wood_supply.get(Good::Clay), 0);

        let mut short_stone = Supply::default();
        short_stone.set(Good::Clay, 3);
        short_stone.set(Good::Reed, 2);
        short_stone.set(Good::Stone, 2);
        assert_eq!(
            apply_hammer_crusher_before_stone_renovation(
                &mut short_stone,
                RenovationHouseMaterial::Clay,
                2,
                1,
            ),
            Err(RenovationError::InsufficientResource {
                good: Good::Stone,
                required: 3,
                available: 2,
            })
        );
        assert_eq!(short_stone.get(Good::Clay), 3);
        assert_eq!(short_stone.get(Good::Reed), 2);
        assert_eq!(short_stone.get(Good::Stone), 2);
    }

    #[test]
    fn d014_production_flow_grants_bonus_then_optional_room_before_stone_renovation() {
        use crate::engine::PurchaseMode;
        use crate::model::RoundCard;

        let detail = || Detail::RenovateDetailed {
            bonus_improvement: None,
            instant_baking: vec![],
            purchase_mode: PurchaseMode::Auto,
            pastures: vec![],
            occupancy: None,
        };
        let setup = |clay: u32, reed: u32, stone: u32| {
            let mut game = Game::new(Config::default());
            game.replace_card_set(set());
            let p = &mut game.public.players[0];
            p.played_cards.push("D014".into());
            p.house = House::Clay;
            p.supply.set(Good::Clay, clay);
            p.supply.set(Good::Reed, reed);
            p.supply.set(Good::Stone, stone);
            game.public.active_player = 0;
            if !game
                .public
                .revealed
                .contains(&RoundCard::HouseRedevelopment)
            {
                game.public.revealed.push(RoundCard::HouseRedevelopment);
            }
            game
        };

        // Decline: +2 clay and +1 reed are gained before the 2-stone + 1-reed cash.
        let mut declined = setup(0, 0, 2);
        let transition = declined
            .apply_with_decisions(Action {
                space: Space::HouseRedevelopment,
                detail: detail(),
            })
            .expect("D014 must open the before-renovation offer");
        let crate::pending::Transition::Paused(decision) = transition else {
            panic!("expected the Hammer Crusher room offer");
        };
        assert!(matches!(
            &decision.kind,
            crate::pending::PendingKind::BuildRooms { source_card, .. } if source_card == "D014"
        ));
        assert_eq!(declined.public.players[0].supply.clay, 2);
        assert_eq!(declined.public.players[0].supply.reed, 1);
        assert_eq!(declined.public.players[0].house, House::Clay);
        assert!(
            declined
                .resolve_pending_and_resume(crate::pending::PendingResolution::BuildRooms {
                    sites: vec![],
                })
                .expect("declining the room completes the renovation")
                == crate::pending::Transition::Completed
        );
        let p = &declined.public.players[0];
        assert_eq!(p.house, House::Stone);
        assert_eq!(p.rooms(), 2);
        assert_eq!(p.supply.clay, 2);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.stone, 0);

        // Build one extra clay room before renovating: the new room raises the
        // stone renovation cost to 3 stone and the room costs 5 clay + 2 reed.
        let mut built = setup(3, 2, 3);
        let transition = built
            .apply_with_decisions(Action {
                space: Space::HouseRedevelopment,
                detail: detail(),
            })
            .expect("D014 must open the before-renovation offer");
        assert!(matches!(transition, crate::pending::Transition::Paused(_)));
        let site = crate::engine::room_build_candidates(&built.public.players[0])
            .into_iter()
            .next()
            .expect("a room site is available");
        assert!(
            built
                .resolve_pending_and_resume(crate::pending::PendingResolution::BuildRooms {
                    sites: vec![site],
                })
                .expect("building a room before the renovation must succeed")
                == crate::pending::Transition::Completed
        );
        let p = &built.public.players[0];
        assert_eq!(p.house, House::Stone);
        assert_eq!(p.rooms(), 3);
        assert_eq!(p.supply.clay, 0);
        assert_eq!(p.supply.reed, 0);
        assert_eq!(p.supply.stone, 0);
    }

    // D123 改築準備 (Renovation Preparer): dispatcher-level pin ported from
    // PR #1441 and renamed to main's `AfterRoomBuildGain` vocabulary
    // (main #1570 superseded #1441's duplicate `AfterBuildRoomGain`).
    // End-to-end coverage (A149 extra builds, rollback, replay) lives in
    // `tests/d123_renovation_prep.rs`; this pins the definition and the
    // per-material room-delta gains directly at the clay-construction
    // dispatcher.
    #[test]
    fn d123_definition_and_dispatcher_room_material_gains() {
        use std::collections::BTreeMap;

        let set = set();
        let def = set
            .definitions
            .iter()
            .find(|c| c.id == "D123")
            .expect("D123 must be in verified_band_d_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::AfterRoomBuildGain {
                    house: House::Wood,
                    good: Good::Clay,
                    amount: 2,
                },
                CardEffect::AfterRoomBuildGain {
                    house: House::Clay,
                    good: Good::Stone,
                    amount: 2,
                },
            ]
        );

        let run_dispatch = |prev: &Player, after: Player| -> Player {
            let mut players = vec![after];
            let mut cards = CardState::default();
            let mut market = vec![];
            let mut delayed_well = BTreeMap::new();
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;
            crate::card_events::dispatch_after_clay_construction(
                &set,
                0,
                prev,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
                &used_spaces,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
            )
            .unwrap();
            players.remove(0)
        };

        // 1 wood room built -> +2 clay, 0 stone.
        let mut prev_wood = Player::new(0, 0);
        prev_wood.played_cards.push("D123".into());
        let mut after_wood = prev_wood.clone();
        after_wood.farm[1].tile = Tile::Room;
        let out_wood = run_dispatch(&prev_wood, after_wood);
        assert_eq!(out_wood.supply.clay, 2);
        assert_eq!(out_wood.supply.stone, 0);

        // 2 clay rooms built -> 0 clay, +4 stone.
        let mut prev_clay = Player::new(0, 0);
        prev_clay.house = House::Clay;
        prev_clay.played_cards.push("D123".into());
        let mut after_clay = prev_clay.clone();
        after_clay.farm[1].tile = Tile::Room;
        after_clay.farm[2].tile = Tile::Room;
        let out_clay = run_dispatch(&prev_clay, after_clay);
        assert_eq!(out_clay.supply.clay, 0);
        assert_eq!(out_clay.supply.stone, 4);

        // 1 stone room built -> no gain.
        let mut prev_stone = Player::new(0, 0);
        prev_stone.house = House::Stone;
        prev_stone.played_cards.push("D123".into());
        let mut after_stone = prev_stone.clone();
        after_stone.farm[1].tile = Tile::Room;
        let out_stone = run_dispatch(&prev_stone, after_stone);
        assert_eq!(out_stone.supply.clay, 0);
        assert_eq!(out_stone.supply.stone, 0);

        // Renovation Wood -> Clay with no new rooms -> no gain.
        let mut after_reno = prev_wood.clone();
        after_reno.house = House::Clay;
        let out_reno = run_dispatch(&prev_wood, after_reno);
        assert_eq!(out_reno.supply.clay, 0);
        assert_eq!(out_reno.supply.stone, 0);
    }

    #[test]
    fn d125_forest_trader_offers_optional_building_resource_purchase() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};
        use crate::pending::PendingResolution;

        let mut set = verified_basic_card_set(2).unwrap();
        let d125 = verified_band_d_cards()
            .into_iter()
            .find(|c| c.id == "D125")
            .unwrap();
        let replace_idx = set
            .definitions
            .iter()
            .position(|c| c.kind == CardKind::Occupation)
            .unwrap();
        set.definitions[replace_idx] = d125;
        let minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occs: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        let mut p0_occs: Vec<String> = vec!["D125".into()];
        p0_occs.extend(
            occs.iter()
                .filter(|id| id.as_str() != "D125")
                .take(6)
                .cloned(),
        );
        let p1_occs: Vec<String> = occs
            .iter()
            .filter(|id| !p0_occs.contains(id))
            .take(7)
            .cloned()
            .collect();
        let mut p0_hand = minors[..7].to_vec();
        p0_hand.extend(p0_occs);
        let mut p1_hand = minors[7..14].to_vec();
        p1_hand.extend(p1_occs);
        let mut game = Game::with_cards_and_hands(
            Config {
                players: 2,
                seed: 125,
                ..Config::default()
            },
            set,
            vec![p0_hand, p1_hand],
        )
        .unwrap();
        game.public.players[0].supply.set(Good::Food, 5);
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "D125".into(),
            },
        })
        .expect("playing D125 succeeds");
        game.apply(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
        let food_before = game.public.players[0].supply.get(Good::Food);
        let stone_before = game.public.players[0].supply.get(Good::Stone);
        game.apply_with_plans(
            Action {
                space: Space::Forest,
                detail: Detail::None,
            },
            None,
            None,
            &crate::harvest::SimpleHarvestDetails,
        )
        .expect("Forest triggers D125 optional building resource buy");
        assert!(game.pending.is_some());
        game.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({ "good": "stone" }),
        })
        .expect("buying 1 stone for 2 food via D125 succeeds");
        assert_eq!(
            game.public.players[0].supply.get(Good::Food),
            food_before - 2
        );
        assert_eq!(
            game.public.players[0].supply.get(Good::Stone),
            stone_before + 1
        );
    }

    #[test]
    fn d057_wholesale_market_and_d108_stonecutter_engine_and_feeding() {
        use crate::engine::{Action, Detail};
        use crate::model::{Config, Game};

        let mut set = verified_basic_card_set(2).unwrap();
        // D057 still comes from the band-D pool; D108 moved to
        // src/cards/per_card/d108.rs (Issue #3218), so its definition is
        // collected from the per-card pool instead.
        let d057 = verified_band_d_cards()
            .into_iter()
            .find(|c| c.id == "D057")
            .unwrap();
        set.definitions.push(d057);
        let d108 = crate::cards::all_per_card_definitions()
            .into_iter()
            .find(|c| c.id == "D108")
            .unwrap();
        set.definitions.push(d108);
        set.definitions
            .sort_by_key(|card| !matches!(card.id.as_str(), "D057" | "D108"));
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let d108 = set.definition("D108").unwrap();
        assert!(d108.effects.iter().any(|e| matches!(
            e,
            CardEffect::HarvestFeedingOptionalExchange { options }
                if options.len() == 1
                    && options[0].give == vec![(Good::Stone, 1)]
                    && options[0].receive_food == 3
        )));
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.public.players[0].supply.wood = 1;
        game.public.players[0].supply.vegetable = 2;
        let food_before = game.public.players[0].supply.food;

        // Round 1: seat 0 plays D057 (costs 1 wood + 2 veg, places 1 food on R2..=R14).
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D057".into(),
            },
        })
        .unwrap();
        for sp in [Space::Forest, Space::ReedBank, Space::ClayPit] {
            game.apply(Action {
                space: sp,
                detail: Detail::None,
            })
            .unwrap();
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.players[0].supply.wood, 0);
        assert_eq!(game.public.players[0].supply.vegetable, 0);
        assert_eq!(game.public.players[0].supply.food, food_before + 1);
    }

    // D145 Roof Examiner moved to src/cards/per_card/d145.rs (Issue #3549):
    // its definition and single-card tests now live there. The per-card
    // definition rejoins through verified_band_d_cards (exact-id chain),
    // so band-D consumers keep seeing D145 from that pool.

    // ---------------- D135 園芸事務長 (Gardening Head Official) ----------------

    /// Plays `id` through the production dispatch path
    /// (`play_validate_pay` + zone move + `dispatch_play`) at `round`,
    /// writing the resulting state back into `player`.
    fn d135_play_via_dispatch(
        set: &CardSet,
        player: &mut Player,
        id: &str,
        kind: CardKind,
        round: u8,
    ) {
        let mut cards = CardState {
            discarded: Default::default(),
            hands: vec![vec![id.to_owned()], vec![]],
            undealt: vec![],
        };
        let mut players = vec![player.clone(), Player::new(1, 0)];
        let mut market = vec![];
        let mut well = std::collections::BTreeMap::new();
        let mut uses = std::collections::BTreeMap::new();
        let limits = std::collections::BTreeMap::new();
        let mut budget = 64u32;
        let mut pending = None;
        {
            let mut ctx = crate::card_zones::CardMoveCtx {
                cards: &mut cards,
                players: &mut players,
                improvement_market: &mut market,
            };
            crate::cards::play_validate_pay(
                set,
                &mut ctx.cards.hands[0],
                &mut ctx.players[0],
                id,
                kind,
                round,
                0,
            )
            .expect("play_validate_pay D135");
            crate::card_zones::play_from_hand(&mut ctx, 0, id).expect("play_from_hand D135");
            crate::card_events::dispatch_play(
                set,
                0,
                id,
                0,
                ctx.cards,
                ctx.players,
                ctx.improvement_market,
                &mut well,
                round,
                &std::collections::BTreeSet::new(),
                &mut budget,
                &mut uses,
                &limits,
                &mut pending,
                kind == CardKind::MinorImprovement,
            )
            .expect("dispatch_play D135");
        }
        assert!(
            pending.is_none(),
            "{id} must not create a pending decision at play time"
        );
        *player = players[0].clone();
    }

    /// Puts `count` vegetables on the player's fields as planted tokens
    /// (printed body: 「畑の上にある野菜」; supply vegetables are separate).
    fn d135_player_with_field_vegetables(id: usize, count: u8) -> Player {
        let mut player = Player::new(id, 0);
        if count > 0 {
            player.farm[1].tile = crate::model::Tile::Field {
                crop: Some(crate::model::Crop::Vegetable),
                remaining: count,
            };
        }
        player
    }

    /// Printed body: occupation, free, 0 points, 3+ players; on play the
    /// single highest 3/6/9+ unstarted-round tier grants 2/3/4 wood and
    /// nothing else (no fences, no cumulative tiers).
    #[test]
    fn d135_definition_and_unstarted_round_tiers_match_printed_body() {
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let card = set.definition("D135").expect("D135 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good: Good::Wood,
                thresholds: vec![(3, 2), (6, 3), (9, 4)],
                fence_spaces: 0,
                build_fences_action: false,
            }));
        assert!(card.effects.contains(&CardEffect::AllPlayerEndGameBonus {
            rule: crate::cards::AllPlayerScoreBonusRule::MostFieldVegetables(2),
        }));

        // unstarted = 14 - round: 9+ -> 4 wood, 6-8 -> 3, 3-5 -> 2, 0-2 -> 0.
        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 0),
            (14, 0),
        ] {
            let mut player = Player::new(0, 0);
            d135_play_via_dispatch(&set, &mut player, "D135", CardKind::Occupation, round);
            assert_eq!(
                player.supply.wood, expected_wood,
                "D135 wood tier mismatch in round {round}"
            );
            assert!(player.pastures.is_empty(), "D135 must not build a pasture");
        }
    }

    /// Printed body: 「得点計算時、畑の上にある野菜が最も多いプレイヤーは
    /// ボーナス2点を得る」 — every seat is compared (not only holders) and
    /// only vegetables standing on fields count, never supply vegetables.
    #[test]
    fn d135_scoring_awards_most_field_vegetables_across_all_seats() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut holder = d135_player_with_field_vegetables(0, 1);
        holder.played_cards.push("D135".to_owned());
        let non_holder_most = d135_player_with_field_vegetables(1, 3);
        let mut supply_only = d135_player_with_field_vegetables(2, 0);
        supply_only.supply.vegetable = 5; // Harvested vegetables never count.

        let players = vec![holder, non_holder_most, supply_only];
        let bonuses = crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &players);
        assert_eq!(
            bonuses,
            vec![0, 2, 0],
            "only the seat with most vegetables on fields scores, holder or not"
        );

        // The same award must arrive in standings' card_bonus category.
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&players, 0),
            &set,
        )
        .unwrap();
        assert_eq!(standings.scores[1].categories["card_bonus"], 2);
        assert_eq!(standings.scores[0].categories["card_bonus"], 0);
        assert_eq!(standings.scores[2].categories["card_bonus"], 0);
    }

    /// Ties award every tied seat and an all-zero board awards everyone,
    /// matching the project decision for the D135/D136/E136 "most" family
    /// (docs/rule-decisions.md, Official Rules p.11, BGA #111957). Without
    /// any D135 in play nothing is awarded.
    #[test]
    fn d135_scoring_tie_and_all_zero_award_every_tied_seat() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut tied_a = d135_player_with_field_vegetables(0, 2);
        tied_a.played_cards.push("D135".to_owned());
        let tied_b = d135_player_with_field_vegetables(1, 2);
        let behind = d135_player_with_field_vegetables(2, 1);
        let tie = vec![tied_a, tied_b, behind];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &tie),
            vec![2, 2, 0]
        );

        let mut zero_holder = d135_player_with_field_vegetables(0, 0);
        zero_holder.played_cards.push("D135".to_owned());
        let all_zero = vec![
            zero_holder,
            d135_player_with_field_vegetables(1, 0),
            d135_player_with_field_vegetables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &all_zero),
            vec![2, 2, 2],
            "an all-zero tie awards every seat, as with E136's most-pastures rule"
        );

        let no_card = vec![
            d135_player_with_field_vegetables(0, 3),
            d135_player_with_field_vegetables(1, 1),
            d135_player_with_field_vegetables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &no_card),
            vec![0, 0, 0],
            "no award while no seat has D135 in play"
        );
    }

    // ---------------- D162 レンガ焼き (Clay Firer) ----------------

    fn d162_set() -> CardSet {
        CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        }
    }

    /// Printed definition: 4-player-only occupation, no cost, 0 points, on-play
    /// 2 clay and the V10 anytime multi-rate exchange profile from
    /// docs/vocab-design/anytime-free-actions.md §5.3.
    #[test]
    fn d162_definition_matches_bga_spec() {
        let set = d162_set();
        let card = set.definition("D162").expect("D162 implemented");
        assert_eq!(card.kind, CardKind::Occupation);
        assert_eq!(card.cost, vec![]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4)
            }
        )));
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2
            }
        )));
        let anytime = card
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::Anytime(spec) => Some(spec),
                _ => None,
            })
            .expect("D162 carries a V10 anytime exchange");
        assert_eq!(
            anytime.allowed_windows,
            vec![
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
            ]
        );
        assert_eq!(anytime.frequency, crate::cards::AnytimeFrequency::Unlimited);
        assert_eq!(
            anytime.commit_boundary,
            crate::cards::CommitBoundary::ReversibleUntilBarrier
        );
        assert!(!anytime.triggers_downstream);
        match &anytime.action {
            crate::cards::AnytimeActionKind::Exchange {
                rates,
                allow_batch_quantity,
            } => {
                assert_eq!(rates.len(), 2);
                assert_eq!(
                    rates[0],
                    crate::cards::AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 2)],
                        gain: vec![(Good::Stone, 1)],
                    }
                );
                assert_eq!(
                    rates[1],
                    crate::cards::AnytimeExchangeRate {
                        cost: vec![(Good::Clay, 3)],
                        gain: vec![(Good::Stone, 2)],
                    }
                );
                assert!(*allow_batch_quantity);
            }
            other => panic!("unexpected anytime action: {other:?}"),
        }
    }

    /// Contract case D162-on-play-clay: playing D162 immediately grants 2 clay.
    #[test]
    fn d162_grants_two_clay_on_play() {
        let set = d162_set();
        let mut hand = vec!["D162".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D162", CardKind::Occupation, 1, 0)
            .expect("D162 should be playable");
        assert_eq!(p.supply.clay, 2, "playing D162 immediately grants 2 clay");
        assert!(p.played_cards.iter().any(|id| id == "D162"));
    }

    /// Minimal engine fixture for the V10 anytime exchange: D162 in play for
    /// the active player, PAD hands so every seat drafts 7/7 like the
    /// `tests/v10_anytime_free_actions_foundation.rs` harness.
    fn d162_engine_game(seed: u64, players: usize) -> Game {
        let mut defs = verified_band_d_three_plus_player_cards();
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); players];
        let mut pad_idx = 0usize;
        for hand in &mut hands {
            for _ in 0..7 {
                let id = format!("PAD_OCC_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
            for _ in 0..7 {
                let id = format!("PAD_MIN_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
        // D162 stays outside the 7/7 draft hands: `give_played_d162` moves it
        // from the undealt pool straight into the owner's played area, exactly
        // like the v10 foundation harness.
        let set = CardSet { definitions: defs };
        let config = Config {
            players,
            seed,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("create game with custom card set")
    }

    fn give_played_d162(game: &mut Game, player: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D162");
        }
        game.cards.undealt.retain(|id| id != "D162");
        if !game.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "D162")
        {
            game.public.players[player]
                .played_cards
                .push("D162".to_owned());
        }
    }

    fn d162_exchange_move() -> crate::engine::FreeAction {
        crate::engine::FreeAction::CardAnytime {
            card_id: "D162".into(),
            effect_index: 2,
            payload: crate::engine::AnytimePayload::RateMix(vec![(0, 1)]),
        }
    }

    /// Contract cases D162-clay-to-stone-exchange (2->1) and
    /// D162-exchange-3-clay-to-2-stone (3->2) through the real V10 engine path.
    #[test]
    fn d162_anytime_exchanges_two_and_three_clay() {
        // With 2 clay only the 2->1 rate is affordable; with 3 clay both
        // rates are offered (2->1 and 3->2).
        for (clay, affordable_rates, rate, expected_stone) in
            [(2u32, 1usize, 0usize, 1u32), (3, 2, 1, 2)]
        {
            let mut game = d162_engine_game(seed_for_case(clay), 4);
            let p = game.public.active_player;
            give_played_d162(&mut game, p);
            game.public.players[p].supply.clay = clay;

            let legal = game.legal_anytime_actions(p);
            let matching = legal
                .iter()
                .filter(|free| {
                    matches!(
                        free,
                        crate::engine::FreeAction::CardAnytime { card_id, .. } if card_id == "D162"
                    )
                })
                .count();
            assert_eq!(
                matching, affordable_rates,
                "{affordable_rates} D162 exchange rate(s) must be affordable with {clay} clay"
            );

            let free = crate::engine::FreeAction::CardAnytime {
                card_id: "D162".into(),
                effect_index: 2,
                payload: crate::engine::AnytimePayload::RateMix(vec![(rate as u8, 1)]),
            };
            game.apply_free(p, free).expect("exchange must succeed");
            assert_eq!(game.public.players[p].supply.clay, 0);
            assert_eq!(
                game.public.players[p].supply.stone, expected_stone,
                "{clay} clay must exchange for {expected_stone} stone"
            );
        }
    }

    fn seed_for_case(clay: u32) -> u64 {
        100 + u64::from(clay)
    }

    /// Contract case D162-exchange-chained-5-clay: conversions have no
    /// per-round cap, so 5 clay becomes 3 stone (3->2 then 2->1); the same
    /// outcome is also reachable as one batched rate mix because
    /// allow_batch_quantity is true.
    #[test]
    fn d162_chained_exchanges_convert_five_clay_into_three_stone() {
        let mut game = d162_engine_game(200, 4);
        let p = game.public.active_player;
        give_played_d162(&mut game, p);
        game.public.players[p].supply.clay = 5;

        // Chained: 3 clay -> 2 stone, then 2 clay -> 1 stone.
        game.apply_free(
            p,
            crate::engine::FreeAction::CardAnytime {
                card_id: "D162".into(),
                effect_index: 2,
                payload: crate::engine::AnytimePayload::RateMix(vec![(1, 1)]),
            },
        )
        .expect("3->2 exchange must succeed");
        assert_eq!(game.public.players[p].supply.clay, 2);
        assert_eq!(game.public.players[p].supply.stone, 2);

        game.apply_free(p, d162_exchange_move())
            .expect("2->1 exchange must succeed");
        assert_eq!(game.public.players[p].supply.clay, 0);
        assert_eq!(game.public.players[p].supply.stone, 3);

        // Batched one-shot equivalent: 5 clay -> 3 stone in a single free
        // action (rate mix of both tiers).
        let mut game = d162_engine_game(201, 4);
        let p = game.public.active_player;
        give_played_d162(&mut game, p);
        game.public.players[p].supply.clay = 5;
        game.apply_free(
            p,
            crate::engine::FreeAction::CardAnytime {
                card_id: "D162".into(),
                effect_index: 2,
                payload: crate::engine::AnytimePayload::RateMix(vec![(0, 1), (1, 1)]),
            },
        )
        .expect("batched 5->3 exchange must succeed");
        assert_eq!(game.public.players[p].supply.clay, 0);
        assert_eq!(game.public.players[p].supply.stone, 3);
    }

    /// Contract case D162-insufficient-clay (scope legal_play): with fewer
    /// than 2 clay no exchange is offered and a hand-crafted submission is
    /// rejected with full rollback.
    #[test]
    fn d162_insufficient_clay_is_rejected_and_rolled_back() {
        let mut game = d162_engine_game(300, 4);
        let p = game.public.active_player;
        let other = 1;
        give_played_d162(&mut game, p);
        game.public.players[p].supply.clay = 1;

        assert!(
            game.legal_anytime_actions(p).iter().all(|free| {
                !matches!(
                    free,
                    crate::engine::FreeAction::CardAnytime { card_id, .. }
                        if card_id == "D162"
                )
            }),
            "no D162 exchange may be offered with 1 clay"
        );

        let hash_before = game.state_hash();
        assert!(game.apply_free(p, d162_exchange_move()).is_err());
        assert_eq!(game.public.players[p].supply.clay, 1);
        assert_eq!(game.public.players[p].supply.stone, 0);
        assert_eq!(
            game.state_hash(),
            hash_before,
            "failed exchange must roll back"
        );

        // Only the owner may use the card: another player gains nothing.
        game.public.players[other].supply.clay = 2;
        assert!(
            game.legal_anytime_actions(other).is_empty(),
            "the exchange belongs to the D162 owner only"
        );
    }

    // ---------------- D046 ペレット圧縮機 (Pellet Press) ----------------

    fn d046_set() -> CardSet {
        CardSet {
            definitions: verified_band_d_cards(),
        }
    }

    /// Printed definition vs `data/bga-card-specs/D046.json` + the ledger card
    /// text (1-card split from PR #708: 印刷本文どおりに発動条件・対象範囲・
    /// コストを固定する). Cost 2 clay, prerequisite 職業2 (2 occupations),
    /// 0 printed points, played_area, once-per-round reed payment placing
    /// 1 food on each of the next 4 round spaces with round-start collection.
    #[test]
    fn d046_definition_matches_printed_card_text() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        let path = root.join("data").join("bga-card-specs").join("D046.json");
        let text = std::fs::read_to_string(&path).expect("read data/bga-card-specs/D046.json");
        let spec: serde_json::Value = serde_json::from_str(&text).expect("D046 spec is valid JSON");

        // コスト: レンガ2、勝利点0、前提「職業2」。
        assert_eq!(spec["play"]["cost"][0]["good"], "clay");
        assert_eq!(spec["play"]["cost"][0]["amount"], 2);
        assert_eq!(spec["play"]["printed_points"], 0);
        assert_eq!(spec["play"]["prerequisites"][0]["params"]["note"], "職業2");

        let set = d046_set();
        let card = set.definition("D046").expect("D046 implemented");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        assert_eq!(card.cost, vec![(Good::Clay, 2)]);
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumOccupations(2)
            }
        )));

        // 発動条件: 各ラウンド1回まで、葦1を支払ってよい（V10 anytime）。
        let anytime = card
            .effects
            .iter()
            .find_map(|effect| match effect {
                CardEffect::Anytime(spec) => Some(spec),
                _ => None,
            })
            .expect("D046 carries a V10 anytime placement");
        assert_eq!(
            anytime.allowed_windows,
            vec![
                crate::cards::AnytimeWindowKind::OwnTurnBeforeWork,
                crate::cards::AnytimeWindowKind::OwnTurnAfterWork,
                crate::cards::AnytimeWindowKind::HarvestFeeding,
                crate::cards::AnytimeWindowKind::HarvestBeforeBreeding,
                crate::cards::AnytimeWindowKind::OtherPlayerTurn,
            ]
        );
        assert_eq!(
            anytime.frequency,
            crate::cards::AnytimeFrequency::OncePerRound
        );
        assert_eq!(
            anytime.commit_boundary,
            crate::cards::CommitBoundary::HardCommitImmediate
        );
        assert!(!anytime.triggers_downstream);

        // 対象範囲: 以降の4ラウンドのスペースに食料1ずつ。
        match &anytime.action {
            crate::cards::AnytimeActionKind::PlaceOnFutureRoundSpaces {
                cost,
                payload,
                targets,
                allow_batch_quantity,
            } => {
                assert_eq!(*cost, vec![(Good::Reed, 1)]);
                assert_eq!(
                    *payload,
                    crate::model::RoundSpacePayload::Good {
                        good: Good::Food,
                        amount: 1,
                    }
                );
                assert_eq!(
                    *targets,
                    crate::cards::RoundSpaceTargets::Offsets(vec![1, 2, 3, 4])
                );
                assert!(!allow_batch_quantity);
            }
            other => panic!("unexpected anytime action: {other:?}"),
        }

        // これらのラウンドのはじめにその食料を得る。
        assert!(card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::StartRoundCollectOwnRoundSpace)));
    }

    /// Occupation fixture for the printed prerequisite: `occupation_count`
    /// resolves each played id through the set, so the set must actually
    /// contain the Occupation cards the test plays.
    fn d046_set_with_occupations() -> CardSet {
        let mut definitions = d046_set().definitions;
        for id in ["PAD_OCC_0", "PAD_OCC_1"] {
            definitions.push(CardDefinition {
                use_limit: None,
                id: id.to_owned(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
        }
        CardSet { definitions }
    }

    /// Contract case D046-cost-prereq (data/bga-card-tests/D046.json):
    /// legal play needs 2 occupations and 2 clay.
    #[test]
    fn d046_cost_prereq_gates_legal_play() {
        let set = d046_set_with_occupations();
        let card = set.definition("D046").expect("D046 implemented");
        let mut p = Player::new(0, 0);

        // 0 occupations -> refused even with the clay.
        p.supply.clay = 2;
        assert!(!can_play(&set, card, &p, 1, 0), "needs 2 occupations");

        // 1 occupation -> still refused.
        p.played_cards.push("PAD_OCC_0".into());
        assert!(!can_play(&set, card, &p, 1, 0), "1 occupation is not 2");

        // 2 occupations but no clay -> refused.
        p.played_cards.push("PAD_OCC_1".into());
        p.supply.clay = 0;
        assert!(!can_play(&set, card, &p, 1, 0), "needs 2 clay");

        // 2 occupations + 2 clay -> playable.
        p.supply.clay = 2;
        assert!(
            can_play(&set, card, &p, 1, 0),
            "printed cost and prereq met"
        );
    }

    /// Minimal engine fixture for the V10 once-per-round placement: only D046
    /// plus PAD hands (7/7 per seat), like the foundation harness in
    /// `tests/v10_anytime_free_actions_foundation.rs`.
    fn d046_engine_game(seed: u64) -> Game {
        let mut defs = vec![d046_set()
            .definition("D046")
            .expect("D046 implemented")
            .clone()];
        let mut hands: Vec<Vec<String>> = vec![Vec::new(), Vec::new()];
        let mut pad_idx = 0usize;
        for hand in &mut hands {
            for _ in 0..7 {
                let id = format!("PAD_OCC_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::Occupation,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
            for _ in 0..7 {
                let id = format!("PAD_MIN_{pad_idx}");
                pad_idx += 1;
                defs.push(CardDefinition {
                    use_limit: None,
                    id: id.clone(),
                    kind: CardKind::MinorImprovement,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    post_play: crate::cards::PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
        let set = CardSet { definitions: defs };
        let config = Config {
            players: 2,
            seed,
            additional_action_space_enabled: false,
        };
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
            .expect("create game with custom card set")
    }

    fn give_played_d046(game: &mut Game, player: usize) {
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D046");
        }
        game.cards.undealt.retain(|id| id != "D046");
        if !game.public.players[player]
            .played_cards
            .iter()
            .any(|id| id == "D046")
        {
            game.public.players[player]
                .played_cards
                .push("D046".to_owned());
        }
    }

    fn d046_anytime_move() -> crate::engine::FreeAction {
        crate::engine::FreeAction::CardAnytime {
            card_id: "D046".into(),
            effect_index: 1,
            payload: crate::engine::AnytimePayload::Simple,
        }
    }

    /// Advance the fixture through real round boundaries: `apply_free`
    /// validates `revealed.len() == round`, so a direct `public.round`
    /// write would be rejected with "round/revealed count mismatch".
    fn d046_advance_to_round(game: &mut Game, target: u8) {
        while game.public.round < target {
            game.start_round().expect("round start must succeed");
        }
    }

    /// 印刷本文: pay 1 reed once per round to place 1 food on each of the
    /// next 4 round spaces through the real V10 engine path.
    #[test]
    fn d046_pays_one_reed_and_places_food_on_next_four_rounds() {
        let mut game = d046_engine_game(4601);
        let p = game.public.active_player;
        give_played_d046(&mut game, p);
        // Mid-game round: rounds 8..=11 remain ahead of round 14's clamp.
        d046_advance_to_round(&mut game, 7);
        game.public.players[p].supply.reed = 1;
        let round = game.public.round;

        assert!(
            game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "D046 placement must be offered with 1 reed"
        );
        game.apply_free(p, d046_anytime_move())
            .expect("D046 placement must succeed");
        assert_eq!(game.public.players[p].supply.reed, 0, "1 reed paid");

        let deliveries = &game.public.players[p].round_space_deliveries;
        for offset in 1..=4u8 {
            let target = round + offset;
            if target > 14 {
                continue;
            }
            let entries = deliveries
                .get(&target)
                .unwrap_or_else(|| panic!("food must be scheduled for round {target}"));
            assert!(
                entries.iter().any(|delivery| {
                    delivery.card_id == "D046"
                        && delivery.action.is_none()
                        && delivery.payload
                            == crate::model::RoundSpacePayload::Good {
                                good: Good::Food,
                                amount: 1,
                            }
                }),
                "round {target} must hold D046's food"
            );
        }
    }

    /// Gate cases: without reed the action is neither offered nor applicable
    /// (failed use rolls back), other players never see it, and round 14 has
    /// no future round space left to place on.
    #[test]
    fn d046_requires_reed_owner_and_a_future_round_space() {
        let mut game = d046_engine_game(4602);
        let p = game.public.active_player;
        let other = 1 - p;
        give_played_d046(&mut game, p);
        // Mid-game round so the reed and owner gates are the only blockers;
        // the round-14 target gate is exercised at the end of the test.
        d046_advance_to_round(&mut game, 7);

        // No reed -> not offered; a hand-crafted use is rejected and rolls back.
        game.public.players[p].supply.reed = 0;
        assert!(
            !game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "no D046 placement without reed"
        );
        let hash_before = game.state_hash();
        assert!(game.apply_free(p, d046_anytime_move()).is_err());
        assert_eq!(game.state_hash(), hash_before, "failed use must roll back");

        // Another player never gets the offer, even with reed in stock.
        game.public.players[p].supply.reed = 1;
        game.public.players[other].supply.reed = 1;
        assert!(
            !game
                .legal_anytime_actions(other)
                .contains(&d046_anytime_move()),
            "the placement belongs to the D046 owner only"
        );

        // Round 14: no future round space remains, so no offer.
        d046_advance_to_round(&mut game, 14);
        assert!(
            !game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "no target rounds remain in round 14"
        );
    }

    /// 各ラウンド1回: one use per round, the placed food is gained at the
    /// round start, and the next round opens a fresh use (card_uses reset).
    #[test]
    fn d046_once_per_round_collects_food_at_round_start() {
        let mut game = d046_engine_game(4603);
        let p = game.public.active_player;
        give_played_d046(&mut game, p);
        // Mid-game round: the first use schedules rounds 8..=11 so the round
        // start of round 8 must deliver exactly one food.
        d046_advance_to_round(&mut game, 7);
        game.public.players[p].supply.reed = 2;
        let food_before = game.public.players[p].supply.food;

        game.apply_free(p, d046_anytime_move())
            .expect("first use in the round");
        assert_eq!(game.public.players[p].supply.reed, 1, "1 reed paid");

        // 各ラウンド1回: no second offer, and a hand-crafted use is rejected.
        assert!(
            !game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "second use in the same round must not be offered"
        );
        assert!(game.apply_free(p, d046_anytime_move()).is_err());

        // Round start: gain the food this card scheduled for the new round.
        let opened_round = game.public.round + 1;
        game.start_round().expect("round start must succeed");
        assert_eq!(game.public.round, opened_round);
        assert_eq!(
            game.public.players[p].supply.food,
            food_before + 1,
            "the round-start dispatch gains the placed food"
        );
        assert!(
            !game.public.players[p]
                .round_space_deliveries
                .get(&opened_round)
                .is_some_and(|entries| entries.iter().any(|d| d.card_id == "D046")),
            "D046's delivery for the opened round is consumed"
        );

        // The per-round ledger reset re-opens the once-per-round window and a
        // second use accumulates on the overlapping future rounds.
        assert!(
            game.legal_anytime_actions(p).contains(&d046_anytime_move()),
            "the next round offers D046 again"
        );
        game.apply_free(p, d046_anytime_move())
            .expect("second use in the next round");
        assert_eq!(game.public.players[p].supply.reed, 0, "second reed paid");
        let overlap = opened_round + 1;
        let d046_entries = game.public.players[p]
            .round_space_deliveries
            .get(&overlap)
            .map(|entries| {
                entries
                    .iter()
                    .filter(|delivery| delivery.card_id == "D046")
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(
            d046_entries, 2,
            "overlapping rounds accumulate one food per use"
        );
    }
    // ---------------- D136 家畜活動家 (Animal Activist) ----------------

    /// Puts `count` fenced stables into the player's farm as stable cells
    /// standing on pasture tiles (same definition as the `fenced_stables`
    /// scoring category; unfenced stables on Empty cells never count).
    fn d136_player_with_fenced_stables(id: usize, count: usize) -> Player {
        let mut player = Player::new(id, 0);
        for i in 0..count {
            let cell = 1 + i;
            player.farm[cell].tile = crate::model::Tile::Pasture { id: 0 };
            player.farm[cell].stable = true;
        }
        player
    }

    /// Printed body: occupation, free, 0 points, 3+ players; on play the
    /// single highest 3/6/9+ unstarted-round tier grants 2/3/4 wood and
    /// nothing else (no fences, no cumulative tiers), and at scoring the
    /// player(s) with the most fenced stables each receive 2 bonus points.
    #[test]
    fn d136_definition_and_unstarted_round_tiers_match_printed_body() {
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let card = set.definition("D136").expect("D136 must be registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(
            card.post_play,
            crate::cards::PostPlayDestination::PlayedArea
        );
        assert!(card.effects.contains(&CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(3),
        }));
        assert!(card
            .effects
            .contains(&CardEffect::OnPlayUnstartedRoundsWoodAndFence {
                good: Good::Wood,
                thresholds: vec![(3, 2), (6, 3), (9, 4)],
                fence_spaces: 0,
                build_fences_action: false,
            }));
        assert!(card.effects.contains(&CardEffect::AllPlayerEndGameBonus {
            rule: crate::cards::AllPlayerScoreBonusRule::MostFencedStables(2),
        }));

        // unstarted = 14 - round: 9+ -> 4 wood, 6-8 -> 3, 3-5 -> 2, 0-2 -> 0.
        for (round, expected_wood) in [
            (1, 4),
            (5, 4),
            (6, 3),
            (8, 3),
            (9, 2),
            (11, 2),
            (12, 0),
            (14, 0),
        ] {
            let mut player = Player::new(0, 0);
            d135_play_via_dispatch(&set, &mut player, "D136", CardKind::Occupation, round);
            assert_eq!(
                player.supply.wood, expected_wood,
                "D136 wood tier mismatch in round {round}"
            );
            assert!(player.pastures.is_empty(), "D136 must not build a pasture");
        }
    }

    /// Printed body: 「得点計算時、柵内厩が最多のプレイヤーはボーナス2点を得る」
    /// — every seat is compared (not only holders) and only farm cells with a
    /// stable on a pasture tile count.
    #[test]
    fn d136_scoring_awards_most_fenced_stables_across_all_seats() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut holder = d136_player_with_fenced_stables(0, 1);
        holder.played_cards.push("D136".to_owned());
        let non_holder_most = d136_player_with_fenced_stables(1, 3);
        let mut zero_fenced = d136_player_with_fenced_stables(2, 0);
        zero_fenced.supply.vegetable = 5; // Supply vegetables never count.

        let players = vec![holder, non_holder_most, zero_fenced];
        let bonuses = crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &players);
        assert_eq!(
            bonuses,
            vec![0, 2, 0],
            "only the seat with most fenced stables scores, holder or not"
        );

        // The same award must arrive in standings' card_bonus category.
        let set = CardSet {
            definitions: verified_band_d_three_plus_player_cards(),
        };
        let standings = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&players, 0),
            &set,
        )
        .unwrap();
        assert_eq!(standings.scores[1].categories["card_bonus"], 2);
        assert_eq!(standings.scores[0].categories["card_bonus"], 0);
        assert_eq!(standings.scores[2].categories["card_bonus"], 0);
    }

    /// Ties award every tied seat and an all-zero board awards everyone,
    /// matching the project decision for the D135/D136/E136 "most" family
    /// (docs/rule-decisions.md, Official Rules p.11, BGA #111957). Without
    /// any D136 in play nothing is awarded.
    #[test]
    fn d136_scoring_tie_and_all_zero_award_every_tied_seat() {
        let defs = verified_band_d_three_plus_player_cards();

        let mut tied_a = d136_player_with_fenced_stables(0, 2);
        tied_a.played_cards.push("D136".to_owned());
        let tied_b = d136_player_with_fenced_stables(1, 2);
        let behind = d136_player_with_fenced_stables(2, 1);
        let tie = vec![tied_a, tied_b, behind];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &tie),
            vec![2, 2, 0]
        );

        let mut zero_holder = d136_player_with_fenced_stables(0, 0);
        zero_holder.played_cards.push("D136".to_owned());
        let all_zero = vec![
            zero_holder,
            d136_player_with_fenced_stables(1, 0),
            d136_player_with_fenced_stables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &all_zero),
            vec![2, 2, 2],
            "an all-zero tie awards every seat, as with E136's most-pastures rule"
        );

        let no_card = vec![
            d136_player_with_fenced_stables(0, 3),
            d136_player_with_fenced_stables(1, 1),
            d136_player_with_fenced_stables(2, 0),
        ];
        assert_eq!(
            crate::cards::all_player_end_game_bonuses_for_definitions(&defs, &no_card),
            vec![0, 0, 0],
            "no award while no seat has D136 in play"
        );
    }

    // D163 旅する壁職人 (Journeyman Bricklayer): definition pin and the
    // contract cases of data/bga-card-tests/D163.json driven through the
    // clay-construction dispatcher (the site both `engine::renovate` and the
    // Build Rooms action reach). These pins cover the five contract ids plus
    // the per-room unit for a two-stone-room action.
    #[test]
    fn d163_definition_and_other_player_stone_construction_gains() {
        use std::collections::BTreeMap;

        // D163 lives in the player-count-restricted deck (a leading
        // MinimumPlayers(4) run covers every effect, so it must not sit in
        // `verified_band_d_cards`, which 3-player raw-set fixtures project).
        let set = CardSet {
            definitions: verified_band_d_cards()
                .into_iter()
                .chain(verified_band_d_three_plus_player_cards())
                .collect(),
        };
        let def = set
            .definitions
            .iter()
            .find(|c| c.id == "D163")
            .expect("D163 must be in verified_band_d_three_plus_player_cards");
        assert_eq!(def.kind, CardKind::Occupation);
        assert!(def.cost.is_empty());
        assert_eq!(def.points, 0);
        assert_eq!(
            def.effects,
            vec![
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4)
                },
                CardEffect::OnPlayGain {
                    good: Good::Stone,
                    amount: 2
                },
                CardEffect::AfterOtherPlayerRenovationToHouseGain {
                    house: House::Stone,
                    good: Good::Stone,
                    amount: 1
                },
                CardEffect::AfterOtherPlayerRoomBuildGain {
                    house: House::Stone,
                    good: Good::Stone,
                    amount: 1
                },
            ]
        );

        // Contract D163-on-play-stone: playing D163 grants 2 stone.
        let mut hand = vec!["D163".to_string()];
        let mut p = Player::new(0, 0);
        play(&set, &mut hand, &mut p, "D163", CardKind::Occupation, 1, 0).unwrap();
        assert_eq!(p.supply.stone, 2);
        assert_eq!(p.played_cards, vec!["D163"]);

        // Seat 0 owns D163; seat 1 is the acting player (seat 2 pads the
        // table so the other-player scan has a third seat to skip).
        fn run_clay_construction(
            set: &CardSet,
            owner: &Player,
            prev_actor: &Player,
            after_actor: Player,
        ) -> Vec<Player> {
            let mut players = vec![owner.clone(), after_actor, Player::new(2, 0)];
            let mut cards = CardState::default();
            let mut market = vec![];
            let mut delayed_well = BTreeMap::new();
            let used_spaces = std::collections::BTreeSet::new();
            let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
            let mut card_uses = BTreeMap::new();
            let mut card_uses_game = BTreeMap::new();
            let card_use_limits = BTreeMap::new();
            let mut pending = None;
            crate::card_events::dispatch_after_clay_construction(
                set,
                1,
                prev_actor,
                None,
                &mut cards,
                &mut players,
                &mut market,
                &mut delayed_well,
                1,
                &used_spaces,
                &mut event_budget,
                &mut card_uses,
                &mut card_uses_game,
                &card_use_limits,
                &mut pending,
                false,
            )
            .unwrap();
            players
        }

        let owner = {
            let mut p = Player::new(0, 0);
            p.played_cards.push("D163".into());
            p
        };

        // Contract D163-other-player-stone-action: another player renovates
        // clay -> stone and the owner gains 1 stone. (A direct wood -> stone
        // renovation fires the same way; the gate is the post-action house.)
        let mut prev_clay = Player::new(1, 0);
        prev_clay.house = House::Clay;
        let mut after_stone = prev_clay.clone();
        after_stone.house = House::Stone;
        let players = run_clay_construction(&set, &owner, &prev_clay, after_stone);
        assert_eq!(players[0].supply.stone, 1);

        // Contract D163-other-player-clay-renovation-no-trigger: wood -> clay
        // fires nothing (the printed target is the stone house).
        let prev_wood = Player::new(1, 0);
        let mut after_clay = prev_wood.clone();
        after_clay.house = House::Clay;
        let players = run_clay_construction(&set, &owner, &prev_wood, after_clay);
        assert_eq!(players[0].supply.stone, 0);

        // Contract D163-other-player-stone-room: another player already in a
        // stone house builds one stone room; 1 stone per room.
        let mut prev_stone = Player::new(1, 0);
        prev_stone.house = House::Stone;
        let mut after_room = prev_stone.clone();
        after_room.farm[1].tile = Tile::Room;
        let players = run_clay_construction(&set, &owner, &prev_stone, after_room);
        assert_eq!(players[0].supply.stone, 1);

        // The printed "builds a stone room" is per room: a two-room action
        // pays twice (docs/rule-decisions.md 2026-12-14 D162-D166 plan A).
        let mut after_two_rooms = prev_stone.clone();
        after_two_rooms.farm[1].tile = Tile::Room;
        after_two_rooms.farm[2].tile = Tile::Room;
        let players = run_clay_construction(&set, &owner, &prev_stone, after_two_rooms);
        assert_eq!(players[0].supply.stone, 2);

        // Contract D163-own-stone-renovation-no-trigger: the owner's own
        // renovation never fires (seat 0 acts while D163 sits on seat 0).
        let mut owner_clay = owner.clone();
        owner_clay.house = House::Clay;
        let mut owner_stone = owner_clay.clone();
        owner_stone.house = House::Stone;
        let mut players = vec![owner_stone, Player::new(1, 0)];
        let mut cards = CardState::default();
        let mut market = vec![];
        let mut delayed_well = BTreeMap::new();
        let used_spaces = std::collections::BTreeSet::new();
        let mut event_budget = crate::model::DEFAULT_EVENT_BUDGET;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        crate::card_events::dispatch_after_clay_construction(
            &set,
            0,
            &owner_clay,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut delayed_well,
            1,
            &used_spaces,
            &mut event_budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
        )
        .unwrap();
        assert_eq!(players[0].supply.stone, 0);
    }

    // ---- D132 隠れ農夫 (Hide Farmer): scoring-time unused-space exemption ----

    use crate::player_targeting::commit_unused_space_food_exemption;

    /// A D132 owner on a fresh farm whose starting rooms at cells 0 and 5
    /// are cleared: all 15 farm cells are unused scoring spaces, so `unused`
    /// starts at -15 before any exemption.
    fn d132_owner(id: usize, food: u32) -> Player {
        let mut player = Player::new(id, 0);
        player.farm[0].tile = Tile::Empty;
        player.farm[5].tile = Tile::Empty;
        player.supply.set(Good::Food, food);
        player.played_cards.push("D132".to_owned());
        player
    }

    /// A finished farm whose only negative component is the two unused farm
    /// spaces left at cells 0 and 5: the starting rooms there are cleared
    /// while the two planted fields and three occupied pastures keep the
    /// band-C C135 村長 fixture shape.
    fn d132_zero_negative_farmer(id: usize) -> Player {
        let mut player = Player::new(id, 0);
        player.farm[0].tile = Tile::Empty;
        player.farm[5].tile = Tile::Empty;
        player.farm[1].tile = Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 1,
        };
        player.farm[2].tile = Tile::Field {
            crop: Some(Crop::Vegetable),
            remaining: 1,
        };
        let pasture_cells = [vec![3, 4, 8, 9], vec![6, 7, 11, 12], vec![10, 13, 14]];
        for (pasture_id, cells) in (0_u8..).zip(&pasture_cells) {
            for &cell in cells {
                player.farm[cell].tile = Tile::Pasture { id: pasture_id };
            }
        }
        player.pastures = vec![
            crate::model::Pasture {
                id: 0,
                cells: pasture_cells[0].clone(),
                animal: Some(Animal::Sheep),
                quantity: 1,
            },
            crate::model::Pasture {
                id: 1,
                cells: pasture_cells[1].clone(),
                animal: Some(Animal::Boar),
                quantity: 1,
            },
            crate::model::Pasture {
                id: 2,
                cells: pasture_cells[2].clone(),
                animal: Some(Animal::Cattle),
                quantity: 1,
            },
        ];
        player
    }

    #[test]
    fn d132_definition_declares_the_printed_scoring_exemption() {
        let card = verified_band_d_three_plus_player_cards()
            .into_iter()
            .find(|card| card.id == "D132")
            .expect("D132 must be defined in verified_band_d_three_plus_player_cards");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
        assert!(card.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::EndGameBonus {
                rule: ScoreBonusRule::UnusedSpaceExemption
            }
        )));
    }

    #[test]
    fn d132_pays_one_food_per_unused_space_and_negates_the_penalty() {
        let mut owner = d132_owner(0, 3);
        let before = crate::score::score(&owner);
        assert_eq!(before.categories["unused"], -15);

        // Any number of spaces may be chosen: three of the fifteen.
        let exempted = commit_unused_space_food_exemption(&mut owner, &[0, 1, 4])
            .expect("three affordable spaces commit");
        assert_eq!(exempted, 3);
        assert_eq!(owner.supply.get(Good::Food), 0);
        assert_eq!(owner.unused_space_food_exemptions, 3);
        let after = crate::score::score(&owner);
        assert_eq!(after.categories["unused"], -12);
        assert_eq!(after.total, before.total + 3);

        // A second owner pays for a subset only: one space out of fifteen.
        let mut partial = d132_owner(1, 5);
        let exempted = commit_unused_space_food_exemption(&mut partial, &[7])
            .expect("one affordable space commits");
        assert_eq!(exempted, 1);
        assert_eq!(partial.supply.get(Good::Food), 4);
        assert_eq!(crate::score::score(&partial).categories["unused"], -14);
    }

    #[test]
    fn d132_declining_keeps_the_penalty_and_the_food() {
        let mut owner = d132_owner(0, 2);
        let before = crate::score::score(&owner).total;
        let exempted = commit_unused_space_food_exemption(&mut owner, &[])
            .expect("an empty selection declines the payment");
        assert_eq!(exempted, 0);
        assert_eq!(owner.supply.get(Good::Food), 2);
        assert_eq!(owner.unused_space_food_exemptions, 0);
        assert_eq!(crate::score::score(&owner).total, before);
    }

    #[test]
    fn d132_insufficient_food_limits_the_exemption_to_the_affordable_prefix() {
        let mut owner = d132_owner(0, 2);
        let exempted = commit_unused_space_food_exemption(&mut owner, &[0, 1, 2, 3, 4])
            .expect("the affordable prefix commits instead of failing");
        assert_eq!(exempted, 2);
        assert_eq!(owner.supply.get(Good::Food), 0);
        assert_eq!(owner.unused_space_food_exemptions, 2);
        assert_eq!(crate::score::score(&owner).categories["unused"], -13);
    }

    #[test]
    fn d132_only_the_owners_unused_scoring_spaces_can_be_exempted() {
        let mut owner = d132_owner(0, 5);
        // A room and a stable both count as used spaces (「未使用の農場スペース」).
        owner.farm[2].tile = Tile::Room;
        owner.farm[3].stable = true;
        assert!(
            commit_unused_space_food_exemption(&mut owner, &[2]).is_err(),
            "a used space can never be bought off"
        );
        assert!(
            commit_unused_space_food_exemption(&mut owner, &[3]).is_err(),
            "a stable counts as used"
        );
        assert_eq!(owner.supply.get(Good::Food), 5);
        assert_eq!(owner.unused_space_food_exemptions, 0);

        // Without the printed card there is no exemption at all, and another
        // player's farm is out of scope by construction: sites address the
        // owner's own farm cells. Duplicate selections collapse.
        let mut without_card = Player::new(1, 0);
        without_card.supply.set(Good::Food, 5);
        assert!(
            commit_unused_space_food_exemption(&mut without_card, &[0]).is_err(),
            "the exemption requires the played D132"
        );
        let exempted = commit_unused_space_food_exemption(&mut owner, &[5, 5, 6])
            .expect("duplicate selections collapse to one payment each");
        assert_eq!(exempted, 2);
        assert_eq!(owner.unused_space_food_exemptions, 2);
    }

    #[test]
    fn d132_reaggregated_scores_never_charge_the_exemption_again() {
        let mut owner = d132_owner(0, 4);
        commit_unused_space_food_exemption(&mut owner, &[0, 1, 2, 3]).expect("commit exactly once");
        assert_eq!(owner.supply.get(Good::Food), 0);
        let first = crate::score::score(&owner);
        for _ in 0..3 {
            assert_eq!(crate::score::score(&owner), first);
        }
        assert_eq!(owner.supply.get(Good::Food), 0);
        assert_eq!(owner.unused_space_food_exemptions, 4);
    }

    #[test]
    fn d132_full_exemption_qualifies_for_the_village_chief_bonus() {
        let mut definitions = verified_band_c_cards();
        definitions.extend(verified_band_d_three_plus_player_cards());
        let set = CardSet { definitions };

        let mut farmer = d132_zero_negative_farmer(0);
        farmer.played_cards.push("D132".to_owned());
        farmer.supply.set(Good::Food, 2);
        assert_eq!(
            crate::score::score(&farmer).categories["unused"],
            -2,
            "cells 0 and 5 are the farmer's only negative component"
        );

        let mut constable = Player::new(1, 0);
        constable.played_cards.push("C135".to_owned());

        // Without the payment the -1s stay and 村長 grants nothing.
        let before = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(
                &[farmer.clone(), constable.clone()],
                0,
            ),
            &set,
        )
        .unwrap();
        assert_eq!(
            before.scores[0].categories.get("cross_player_card_bonus"),
            None
        );

        // Paying 1 food per space negates the penalty (never a positive
        // score), so every category is >= 0 and the C135 bonus lands.
        let exempted = commit_unused_space_food_exemption(&mut farmer, &[0, 5])
            .expect("both unused spaces are affordable");
        assert_eq!(exempted, 2);
        let after = crate::score::standings_with_cards(
            &crate::score::ScoringInput::with_uniform_hand_len(&[farmer, constable], 0),
            &set,
        )
        .unwrap();
        assert_eq!(after.scores[0].categories["unused"], 0);
        assert_eq!(after.scores[0].categories["cross_player_card_bonus"], 3);
    }

    /// D025 魔女の踊り場: CardKind::MultiType keeps role counting fail-closed.
    /// BGG #2555413 (docs/rule-decisions.md 2026-12-14 Lane-C Batch C0): the
    /// card counts as at most ONE of its three roles per single condition
    /// check, and the per-check role-choice foundation is not implemented yet,
    /// so no counting helper may count the card toward a role automatically —
    /// neither the occupation side nor the improvement side.
    #[test]
    fn d025_multi_type_counts_no_role_until_role_choice_exists() {
        let set = set();
        let mut player = Player::new(0, 0);
        player.played_cards.push("D025".to_string());
        assert_eq!(
            occupation_count(&set, &player),
            0,
            "the occupation side of D025 must not be counted yet"
        );
        assert_eq!(
            improvement_count_in_front(&set, &player),
            0,
            "the improvement (fireplace) side of D025 must not be counted yet"
        );
    }

    /// D025 is registered with the printed cost/points and — per the Lookout
    /// dev errata (BGG #2592254) and the printed text — with no effects at all
    /// (no Fireplace conversion and no on-play plow).
    #[test]
    fn d025_is_a_costless_zero_point_effectless_multi_type_card() {
        let set = set();
        let card = set.definition("D025").expect("D025 in the band D pool");
        assert_eq!(card.kind, CardKind::MultiType);
        assert!(card.cost.is_empty(), "D025 has no printed cost");
        assert_eq!(card.points, 0, "D025 prints 0 VP");
        assert!(
            card.effects.is_empty(),
            "D025 must carry no effects: the errata denies the Fireplace conversion and the printed text has no on-play plow"
        );
    }

    // ---- D138 Pet Lover (Issue #2262, successors of PRs #1613/#2163) ----
    // Contract: data/bga-card-tests/D138.json (sheep/boar/cattle exact-one
    // gain, optional decline, not-triggered on 2). Ledger card_text
    // (data/bga-card-base-ledger.csv D138): when using an accumulation space
    // with exactly 1 animal, leave it there and instead gain 1 animal of the
    // same kind from the common supply, plus 3 food and 1 grain.

    fn d138_three_player_game() -> Game {
        use crate::cards::card_set_for_game;
        let set = card_set_for_game(3, true);
        assert!(set.definition("D138").is_some(), "D138 in 3p pool");
        let config = Config {
            players: 3,
            seed: 0xD138,
            additional_action_space_enabled: false,
        };
        let mut game = Game::with_cards(config, set).expect("valid D138 game");
        // with_cards draws the start player from the seed; seat 0 must be
        // the active player here or the market action runs for another seat
        // and D138 (owned by seat 0) never triggers.
        game.public.active_player = 0;
        game.public.start_player = 0;
        // Keep the card partition valid: D138 starts in exactly one zone.
        game.cards.hands.iter_mut().for_each(|hand| {
            hand.retain(|id| id != "D138");
        });
        game.cards.undealt.retain(|id| id != "D138");
        game.public.players[0].played_cards.push("D138".to_string());
        for round_card in [
            crate::model::RoundCard::SheepMarket,
            crate::model::RoundCard::PigMarket,
            crate::model::RoundCard::CattleMarket,
        ] {
            if !game.public.revealed.contains(&round_card) {
                game.public.revealed.push(round_card);
            }
        }
        game
    }

    fn d138_pet_plan(animal: crate::model::Animal) -> serde_json::Value {
        serde_json::to_value(crate::engine::AnimalPlan {
            animal,
            to_pastures: vec![],
            to_stables: vec![],
            pet: true,
            cook: 0,
            discard: 0,
            to_cards: vec![],
        })
        .expect("AnimalPlan serializes")
    }

    #[test]
    fn d138_definition_free_occupation_minimum_three_players() {
        let binding = set();
        let card = binding.definition("D138").expect("D138 registered");
        assert_eq!(card.kind, CardKind::Occupation);
        assert!(card.cost.is_empty());
        assert_eq!(card.points, 0);
        assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::AfterWorkerAnimalSpaceLeaveOne { spaces, gain_food: 3, gain_grain: 1, .. }
            if spaces == &vec![Space::SheepMarket, Space::PigMarket, Space::CattleMarket]
        )));
        assert!(card.effects.iter().any(|e| matches!(
            e,
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(3)
            }
        )));
        assert!(crate::cards::card_set_for_game(3, true)
            .definition("D138")
            .is_some());
        assert!(crate::cards::card_set_for_game(4, true)
            .definition("D138")
            .is_some());
        assert!(crate::cards::card_set_for_game(2, true)
            .definition("D138")
            .is_none());
    }

    #[test]
    fn d138_real_sheep_market_grain_receipt_notifies_c120_and_b021_on_accept_only() {
        use crate::engine::{Action, AnimalPlan, Detail};
        use crate::model::{Animal, Good};

        let set = crate::cards::card_set_for_game(4, true);
        let featured = ["C120", "D138", "B021"];
        let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![], vec![]];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut deck = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
            for (seat, hand) in hands.iter_mut().enumerate() {
                let reserved = if seat == 0 {
                    if kind == CardKind::Occupation {
                        2
                    } else {
                        1
                    }
                } else {
                    0
                };
                hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 0xD138,
                additional_action_space_enabled: false,
            },
            set,
            hands,
            0,
        )
        .unwrap();
        let work = |game: &mut Game, seat, space, detail| {
            assert_eq!(game.public.active_player, seat);
            assert!(game.legal_spaces().contains(&space));
            game.apply(Action { space, detail }).unwrap();
        };
        let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
        for round in 1..=4 {
            assert_eq!(game.public.round, round);
            match round {
                1 => work(&mut game, 0, Space::Lessons, occupation("C120")),
                2 => work(&mut game, 0, Space::Lessons, occupation("D138")),
                _ => work(&mut game, 0, Space::ResourceMarket, Detail::None),
            }
            if game.legal_spaces().contains(&Space::SheepMarket) {
                let sheep = game.public.animal_accumulations[&Space::SheepMarket];
                work(
                    &mut game,
                    1,
                    Space::SheepMarket,
                    Detail::Animals(AnimalPlan {
                        animal: Animal::Sheep,
                        to_pastures: vec![],
                        to_stables: vec![],
                        pet: false,
                        cook: 0,
                        discard: sheep,
                        to_cards: vec![],
                    }),
                );
            } else {
                work(&mut game, 1, Space::ClayPit, Detail::None);
            }
            work(&mut game, 2, Space::ReedBank, Detail::None);
            work(&mut game, 3, Space::Fishing, Detail::None);
            if round == 2 {
                work(
                    &mut game,
                    0,
                    Space::MeetingPlace,
                    Detail::PlayMinor {
                        card_id: "B021".into(),
                    },
                );
            } else {
                work(&mut game, 0, Space::Forest, Detail::None);
            }
            for (seat, space) in [Space::DayLaborer, Space::GrainSeeds, Space::Grove]
                .into_iter()
                .enumerate()
            {
                work(&mut game, seat + 1, space, Detail::None);
            }
        }
        assert_eq!(game.public.round, 5);
        assert_eq!(game.public.animal_accumulations[&Space::SheepMarket], 1);
        let before = game.public.players[0].supply.clone();
        let t = game
            .apply_with_decisions(Action {
                space: Space::SheepMarket,
                detail: Detail::Animals(AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            })
            .unwrap();
        let crate::pending::Transition::Paused(decision) = t else {
            panic!("D138 must offer its owner the choice");
        };
        assert_eq!(decision.player, 0);
        let mut declined = game.clone();
        for (g, confirmed) in [(&mut game, true), (&mut declined, false)] {
            let done = g
                .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                    payload: serde_json::json!({"confirmed": confirmed, "plan": d138_pet_plan(Animal::Sheep)}),
                })
                .unwrap();
            assert!(matches!(done, crate::pending::Transition::Completed));
            let supply = &g.public.players[0].supply;
            let received = u32::from(confirmed);
            assert_eq!(supply.grain, before.grain + received);
            assert_eq!(supply.clay, before.clay + received);
            assert_eq!(supply.food, before.food + 4 * received);
            assert_eq!(
                g.public.card_accumulations[&0]["C120"][&Good::Clay],
                8 - received
            );
            assert_eq!(
                g.public.card_accumulations[&0]["B021"][&Good::Food],
                4 - received
            );
            assert_eq!(g.public.players[0].animal_count(Animal::Sheep), 1);
            assert_eq!(
                g.public
                    .animal_accumulations
                    .get(&Space::SheepMarket)
                    .copied()
                    .unwrap_or(0),
                received
            );
            assert_eq!(
                Game::load_json(&g.save_json().unwrap()).unwrap().public,
                g.public
            );
        }
    }

    #[test]
    fn d138_exact_one_sheep_accept_leaves_sheep_and_gains_matching_animal_food_grain() {
        use crate::model::Animal;
        let mut game = d138_three_player_game();
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        let (food0, grain0, sheep0) = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.grain,
            game.public.players[0].animal_count(Animal::Sheep),
        );
        let t = game
            .apply_with_decisions(Action {
                space: Space::SheepMarket,
                detail: crate::engine::Detail::Animals(crate::engine::AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            })
            .unwrap();
        let decision = match t {
            crate::pending::Transition::Paused(d) => d,
            crate::pending::Transition::Completed => panic!("D138 must offer choice"),
        };
        assert_eq!(decision.player, 0);
        let done = game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "plan": d138_pet_plan(Animal::Sheep)}),
        }).unwrap();
        assert!(matches!(done, crate::pending::Transition::Completed));
        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food0 + 3);
        assert_eq!(p.supply.grain, grain0 + 1);
        assert_eq!(p.animal_count(Animal::Sheep), sheep0 + 1);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            Some(&1)
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn d138_exact_one_boar_accept_leaves_boar_and_gains_matching_animal_food_grain() {
        use crate::model::Animal;
        let mut game = d138_three_player_game();
        game.public.animal_accumulations.insert(Space::PigMarket, 1);
        let (food0, grain0, boar0) = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.grain,
            game.public.players[0].animal_count(Animal::Boar),
        );
        let t = game
            .apply_with_decisions(Action {
                space: Space::PigMarket,
                detail: crate::engine::Detail::Animals(crate::engine::AnimalPlan {
                    animal: Animal::Boar,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            })
            .unwrap();
        let decision = match t {
            crate::pending::Transition::Paused(d) => d,
            crate::pending::Transition::Completed => panic!("D138 must offer choice"),
        };
        assert_eq!(decision.player, 0);
        let done = game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "plan": d138_pet_plan(Animal::Boar)}),
        }).unwrap();
        assert!(matches!(done, crate::pending::Transition::Completed));
        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food0 + 3);
        assert_eq!(p.supply.grain, grain0 + 1);
        assert_eq!(p.animal_count(Animal::Boar), boar0 + 1);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::PigMarket),
            Some(&1)
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn d138_exact_one_cattle_accept_leaves_cattle_and_gains_matching_animal_food_grain() {
        use crate::model::Animal;
        let mut game = d138_three_player_game();
        game.public
            .animal_accumulations
            .insert(Space::CattleMarket, 1);
        let (food0, grain0, cattle0) = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.grain,
            game.public.players[0].animal_count(Animal::Cattle),
        );
        let t = game
            .apply_with_decisions(Action {
                space: Space::CattleMarket,
                detail: crate::engine::Detail::Animals(crate::engine::AnimalPlan {
                    animal: Animal::Cattle,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            })
            .unwrap();
        let decision = match t {
            crate::pending::Transition::Paused(d) => d,
            crate::pending::Transition::Completed => panic!("D138 must offer choice"),
        };
        assert_eq!(decision.player, 0);
        let done = game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "plan": d138_pet_plan(Animal::Cattle)}),
        }).unwrap();
        assert!(matches!(done, crate::pending::Transition::Completed));
        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food0 + 3);
        assert_eq!(p.supply.grain, grain0 + 1);
        assert_eq!(p.animal_count(Animal::Cattle), cattle0 + 1);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::CattleMarket),
            Some(&1)
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn d138_optional_decline_takes_animal_normally_without_food_grain() {
        use crate::model::Animal;
        let mut game = d138_three_player_game();
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 1);
        let (food0, grain0, sheep0) = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.grain,
            game.public.players[0].animal_count(Animal::Sheep),
        );
        let t = game
            .apply_with_decisions(Action {
                space: Space::SheepMarket,
                detail: crate::engine::Detail::Animals(crate::engine::AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 0,
                    to_cards: vec![],
                }),
            })
            .unwrap();
        assert!(matches!(t, crate::pending::Transition::Paused(_)));
        let done = game
            .resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
                payload: serde_json::json!({"confirmed": false}),
            })
            .unwrap();
        assert!(matches!(done, crate::pending::Transition::Completed));
        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food0);
        assert_eq!(p.supply.grain, grain0);
        assert_eq!(p.animal_count(Animal::Sheep), sheep0 + 1);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            None
        );
        assert!(!game.has_pending());
    }

    #[test]
    fn d138_two_animals_do_not_trigger_and_take_normally() {
        use crate::model::Animal;
        let mut game = d138_three_player_game();
        game.public
            .animal_accumulations
            .insert(Space::SheepMarket, 2);
        let (food0, grain0, sheep0) = (
            game.public.players[0].supply.food,
            game.public.players[0].supply.grain,
            game.public.players[0].animal_count(Animal::Sheep),
        );
        let t = game
            .apply_with_decisions(Action {
                space: Space::SheepMarket,
                detail: crate::engine::Detail::Animals(crate::engine::AnimalPlan {
                    animal: Animal::Sheep,
                    to_pastures: vec![],
                    to_stables: vec![],
                    pet: true,
                    cook: 0,
                    discard: 1,
                    to_cards: vec![],
                }),
            })
            .unwrap();
        assert!(
            matches!(t, crate::pending::Transition::Completed),
            "no D138 offer on 2 animals"
        );
        let p = &game.public.players[0];
        assert_eq!(p.supply.food, food0);
        assert_eq!(p.supply.grain, grain0);
        assert_eq!(p.animal_count(Animal::Sheep), sheep0 + 1);
        assert_eq!(
            game.public.animal_accumulations.get(&Space::SheepMarket),
            None
        );
        assert!(!game.has_pending());
    }

    /// Dealing must keep every implemented card in exactly one zone. MultiType
    /// cards never sit in a starting hand, so `CardState::deal` has to park
    /// them in `undealt` — otherwise the first production-path play fails
    /// `validate_location_invariant` with "card partition is missing an
    /// implemented card" (PR #2763 CI regression).
    #[test]
    fn d025_deal_keeps_the_multi_type_card_in_exactly_one_zone() {
        let set = set();
        let cards = CardState::deal(&set, 7, 2);
        for hand in &cards.hands {
            assert!(
                !hand.iter().any(|id| id == "D025"),
                "MultiType cards never sit in a starting hand"
            );
        }
        assert_eq!(
            cards.undealt.iter().filter(|id| *id == "D025").count(),
            1,
            "D025 must occupy exactly the undealt zone after the deal"
        );
        let players = vec![Player::new(0, 0), Player::new(1, 0)];
        cards
            .validate_location_invariant(&set, &players)
            .expect("dealt card state must satisfy the location partition invariant");
    }

    #[test]
    fn d025_is_dealt_as_a_minor_improvement_in_the_game_pool() {
        let set = crate::cards::card_set_for_game(2, true);
        let card = set.definition("D025").expect("D025 in the 2p game pool");
        assert_eq!(card.kind, CardKind::MinorImprovement);
        let pool = crate::draft_game::pool_from_card_set(&set);
        assert!(pool.minors.iter().any(|id| id == "D025"));
        assert!(!pool.occupations.iter().any(|id| id == "D025"));
    }

    #[test]
    fn d025_can_be_returned_as_a_fireplace_for_a_cooking_hearth() {
        use crate::engine::PurchaseMode;

        let (mut game, _set) = d007_engine_game(3, 2, 0);
        game.cards.undealt.retain(|id| id != "D025");
        for hand in &mut game.cards.hands {
            hand.retain(|id| id != "D025");
        }
        game.public.active_player = 0;
        game.public.players[0].played_cards.push("D025".into());
        crate::multi_role_card_ops::register_on_play_card_field(
            &mut game.public.players[0],
            "D025",
        )
        .expect("register D025 field");
        assert!(
            !crate::vocab_ext_ops::has_cooking_improvement(&game.public.players[0]),
            "D025 has no Fireplace cooking or baking effect"
        );
        assert!(game
            .public
            .improvement_market
            .contains(&Improvement::Hearth4));
        game.apply(Action {
            space: Space::MajorImprovement,
            detail: Detail::BuyWithMode {
                improvement: Improvement::Hearth4,
                instant_baking: vec![],
                mode: PurchaseMode::ExchangeD025,
            },
        })
        .expect("D025 exchange builds the Cooking Hearth without resources");
        let player = &game.public.players[0];
        assert!(player.improvements.contains(&Improvement::Hearth4));
        assert!(!player.played_cards.iter().any(|id| id == "D025"));
        assert!(player
            .card_fields
            .iter()
            .all(|field| field.spec.card_id != "D025"));
        assert!(game.cards.undealt.iter().any(|id| id == "D025"));
    }
}
