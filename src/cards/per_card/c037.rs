// C037 人工丘の集落 (Dwelling Mound) - per-card definition (Issue #3716).
// Plain line comments only: this file is pulled in via `include!` inside a
// generated `mod` block, where inner doc comments (`//!`) fail with E0753.

use crate::cards::{
    CardDefinition, CardEffect, CardKind, CardRequirement, PassiveRule, PostPlayDestination,
    RoundFilter,
};
use crate::model::Good;

/// Returns the CardDefinition for C037 人工丘の集落 (Dwelling Mound).
///
/// Minor improvement costing 1 food, worth 3 printed points, playable in
/// round 3 or earlier (ledger `card_text` / spec
/// `data/bga-card-specs/C037.json`). From then on, the owner must pay 1 food
/// for each new field tile placed on the farm; a placement they cannot pay
/// for is not allowed at all (unofficial Revised Edition compendium ruling:
/// "You must be able to pay the food cost before placing the field tile"),
/// so the effect is a placement gate, not an after-the-fact charge. Field
/// cards are not field tiles and never pay.
///
/// The gate and charge live at the shared placement boundaries, keyed off
/// the `PassiveRule::FieldTileFoodCost` latch (`Player::
/// field_tile_food_cost_per_tile`): `engine::plow_at` (Farmland / Cultivation
/// actions and the deterministic auto-plow paths), `Player::plow_field`
/// (bonus plows), `field_sow_occ_ops::place_single_field_with_event`, and
/// the `PendingKind::PlowFields` resolution. `available_field` and
/// `sow_hooks::valid_plow_sites_for_player` apply the same affordability
/// test so the action is not even offered when the owner cannot pay.
///
/// Reached through the build.rs per-card collector: `verified_band_a_cards`
/// appends every per-card definition, so the default registry registers
/// C037 exactly once and `card_set_for_game` deals it at 2-4 players (the
/// ledger eligibility columns are "yes" at every count).
pub fn card_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "C037".to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 3,
        effects: vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::RoundIn(RoundFilter::range(1, 3)),
            },
            CardEffect::Passive {
                rule: PassiveRule::FieldTileFoodCost(1),
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[cfg(test)]
mod tests {
    use super::card_definition;
    use crate::cards::{
        all_per_card_definitions, card_set_for_game, play, CardEffect, CardKind, CardRequirement,
        CardSet, PassiveRule, PostPlayDestination, RoundFilter,
    };
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Crop, Game, Good, Player, Space, Tile};

    const ID: &str = "C037";

    const CONTRACT: &str = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/data/bga-card-tests/C037.json"
    ));

    fn set_with_c037() -> CardSet {
        CardSet {
            definitions: vec![card_definition()],
        }
    }

    fn game_with_c037_in_hand() -> Game {
        let set = card_set_for_game(2, true);
        assert!(
            set.definition(ID).is_some(),
            "C037 must be registered in the default deal pool"
        );
        let mut hands = vec![Vec::new(); 2];
        hands[0].push(ID.to_owned());
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut available = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind && card.id != ID);
            for hand in &mut hands {
                let count = hand
                    .iter()
                    .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                    .count();
                hand.extend(
                    available
                        .by_ref()
                        .take(7 - count)
                        .map(|card| card.id.clone()),
                );
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 3716,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap()
    }

    /// A fresh game in which seat 0 already has C037 in play (the latch the
    /// play routes install is set directly, so placement actions can be the
    /// first thing exercised).
    fn game_with_c037_in_play(food: u32) -> Game {
        let mut game = game_with_c037_in_hand();
        game.public.players[0].played_cards.push(ID.to_owned());
        game.public.players[0].field_tile_food_cost_per_tile = 1;
        game.public.players[0].supply.food = food;
        game.public.active_player = 0;
        // Cultivation is a late round space; reveal it so the cultivation
        // scenarios can apply it directly.
        if !game.public.revealed.contains(&crate::model::RoundCard::Cultivation) {
            game.public.revealed.push(crate::model::RoundCard::Cultivation);
        }
        game
    }

    #[test]
    fn c037_definition_matches_the_printed_card() {
        let contract: serde_json::Value =
            serde_json::from_str(CONTRACT).expect("C037 contract JSON");
        assert_eq!(contract["cases"][0]["id"], "C037-field-placement-cost");
        assert_eq!(contract["cases"][2]["expected"]["points_gained"], 3);

        let definition = card_definition();
        assert_eq!(definition.id, "C037");
        assert_eq!(definition.kind, CardKind::MinorImprovement);
        assert_eq!(definition.cost, vec![(Good::Food, 1)], "printed cost: 1 food");
        assert_eq!(definition.points, 3);
        assert_eq!(definition.use_limit, None);
        assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
        assert_eq!(
            definition.effects,
            vec![
                // 「ラウンド3以前に出す」: rounds 1..=3 only.
                CardEffect::Prerequisite {
                    rule: CardRequirement::RoundIn(RoundFilter::range(1, 3)),
                },
                // 「新たな畑タイル1枚につき食料1を支払う」: mandatory per-tile cost.
                CardEffect::Passive {
                    rule: PassiveRule::FieldTileFoodCost(1),
                },
            ]
        );
    }

    #[test]
    fn c037_is_collected_exactly_once_and_dealt_at_every_player_count() {
        let collected: Vec<_> = all_per_card_definitions()
            .into_iter()
            .filter(|definition| definition.id == ID)
            .collect();
        assert_eq!(collected.len(), 1);
        assert_eq!(collected[0], card_definition());

        let registry = crate::registry::build_default_registry().expect("default registry");
        let card = registry
            .get_by_external(ID)
            .expect("C037 must stay catalogued in the default registry");
        assert_eq!(
            card.to_card_definition(),
            card_definition(),
            "registry projection keeps the printed definition"
        );
        for players in 2..=4 {
            assert!(
                card_set_for_game(players, true).definition(ID).is_some(),
                "C037 is dealt at {players} players"
            );
        }
    }

    #[test]
    fn c037_legacy_play_through_round_3_only_and_latches_the_cost() {
        let set = set_with_c037();
        for round in [1_u8, 3] {
            let mut player = Player::new(0, 0);
            player.supply.food = 2;
            let mut hand = vec![ID.to_owned()];
            play(
                &set,
                &mut hand,
                &mut player,
                ID,
                CardKind::MinorImprovement,
                round,
                0,
            )
            .unwrap_or_else(|err| panic!("round {round} play must succeed: {err}"));
            assert_eq!(player.supply.food, 1, "2 in stock - printed cost 1");
            assert_eq!(player.played_cards, vec![ID]);
            assert_eq!(
                player.field_tile_food_cost_per_tile, 1,
                "the per-tile food latch is installed on the legacy play route"
            );
            assert!(hand.is_empty());
        }

        let mut player = Player::new(0, 0);
        player.supply.food = 2;
        let before = player.clone();
        let mut hand = vec![ID.to_owned()];
        assert!(
            play(
                &set,
                &mut hand,
                &mut player,
                ID,
                CardKind::MinorImprovement,
                4,
                0,
            )
            .is_err(),
            "round 4 is past the printed play window"
        );
        assert_eq!(hand, vec![ID.to_owned()], "the card stays in hand");
        assert_eq!(player, before, "nothing changes on a refused play");
    }

    #[test]
    fn c037_live_play_latches_the_cost_and_round_4_is_rejected() {
        let mut game = game_with_c037_in_hand();
        game.public.players[0].supply.food = 3;
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        })
        .expect("playing C037 in round 1 must succeed");
        let owner = &game.public.players[0];
        assert!(owner.played_cards.iter().any(|id| id == ID));
        assert_eq!(
            owner.supply.food, 2,
            "printed cost 1 food paid on play (3 in stock - 1)"
        );
        assert_eq!(
            owner.field_tile_food_cost_per_tile, 1,
            "the dispatcher play route installs the per-tile latch"
        );
        assert_eq!(
            game.public.players[1].field_tile_food_cost_per_tile, 0,
            "the latch belongs to the owner only"
        );
        assert!(!game.cards.hands[0].iter().any(|id| id == ID));

        let mut late = game_with_c037_in_hand();
        late.public.round = 4;
        let food_before = late.public.players[0].supply.food;
        let result = late.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: ID.to_owned(),
            },
        });
        assert!(result.is_err(), "round 4 play must be rejected");
        assert!(late.public.players[0].played_cards.is_empty());
        assert_eq!(late.public.players[0].supply.food, food_before);
        assert_eq!(late.public.players[0].field_tile_food_cost_per_tile, 0);
        assert!(late.cards.hands[0].iter().any(|id| id == ID));
    }

    #[test]
    fn c037_farmland_charges_one_food_per_tile_and_gates_when_broke() {
        // Affordable: the Farmland plow pays 1 food and places the tile.
        let mut game = game_with_c037_in_play(2);
        assert!(
            game.legal_spaces().contains(&Space::Farmland),
            "with food in stock the owner may still plow"
        );
        game.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 6 },
        })
        .expect("paying the C037 cost makes the plow legal");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 1, "one tile placed, one food paid");
        assert!(matches!(owner.farm[6].tile, Tile::Field { .. }));

        // Broke: Farmland leaves the legal placements and the apply is
        // refused without placing anything or inventing food.
        let mut broke = game_with_c037_in_play(0);
        assert!(
            !broke.legal_spaces().contains(&Space::Farmland),
            "without food the owner cannot place a field tile"
        );
        let result = broke.apply(Action {
            space: Space::Farmland,
            detail: Detail::Plow { cell: 6 },
        });
        assert!(result.is_err(), "an unpaid placement must be refused");
        let owner = &broke.public.players[0];
        assert_eq!(owner.supply.food, 0);
        assert!(matches!(owner.farm[6].tile, Tile::Empty));
    }

    #[test]
    fn c037_cultivation_plow_half_charges_but_sow_alone_is_free() {
        // Cultivation's plow half places a new tile: 1 food is paid.
        let mut game = game_with_c037_in_play(1);
        game.public.players[0].supply.grain = 1;
        game.apply(Action {
            space: Space::Cultivation,
            detail: Detail::Cultivate {
                plow: Some(6),
                plantings: vec![],
            },
        })
        .expect("the owner can pay for the cultivation plow");
        let owner = &game.public.players[0];
        assert_eq!(owner.supply.food, 0, "the new tile costs 1 food");
        assert!(matches!(owner.farm[6].tile, Tile::Field { .. }));

        // Sowing onto an already-plowed field places no new tile: free.
        let mut sow_only = game_with_c037_in_play(0);
        sow_only.public.players[0].farm[6].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        sow_only.public.players[0].supply.grain = 1;
        sow_only
            .apply(Action {
                space: Space::Cultivation,
                detail: Detail::Cultivate {
                    plow: None,
                    plantings: vec![crate::engine::Plant {
                        cell: 6,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                },
            })
            .expect("sowing an existing field needs no C037 payment");
        let owner = &sow_only.public.players[0];
        assert_eq!(owner.supply.food, 0, "no tile placed, nothing paid");
        assert_eq!(owner.supply.grain, 0, "the seed itself is still paid");
        assert!(matches!(
            owner.farm[6].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ));
    }

    #[test]
    fn c037_placement_primitives_charge_gate_and_stop_at_the_food_stock() {
        // `engine::plow_at` (Farmland/Cultivation/auto-plow boundary): the
        // first tile is charged, the second is refused once broke.
        let mut player = Player::new(0, 0);
        player.field_tile_food_cost_per_tile = 1;
        player.supply.food = 1;
        crate::engine::plow_at(&mut player, 6, true).expect("first tile is affordable");
        assert_eq!(player.supply.food, 0);
        assert!(matches!(player.farm[6].tile, Tile::Field { .. }));
        assert!(
            crate::engine::plow_at(&mut player, 7, true).is_err(),
            "the unpaid second tile must be refused"
        );
        assert_eq!(player.supply.food, 0, "a refused placement never charges");
        assert!(matches!(player.farm[7].tile, Tile::Empty));

        // Up-to auto-plow places only as many tiles as the food stock pays
        // for, instead of failing the whole "up to 2" effect.
        let mut player = Player::new(0, 0);
        player.field_tile_food_cost_per_tile = 1;
        player.supply.food = 1;
        let placed = crate::engine::auto_plow_up_to_fields(&mut player, 2, true)
            .expect("up-to placement stops at the affordable count");
        assert_eq!(placed, 1);
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.farm_fields(), 1);

        // `Player::plow_field` (bonus-plow boundary) charges the same way.
        let mut player = Player::new(0, 0);
        player.field_tile_food_cost_per_tile = 1;
        assert!(
            player.plow_field().is_err(),
            "a bonus plow without food is refused"
        );
        assert_eq!(player.farm_fields(), 0);
        player.supply.food = 1;
        player.plow_field().expect("the paid bonus plow lands");
        assert_eq!(player.supply.food, 0);
        assert_eq!(player.farm_fields(), 1);

        // Without the card in play nothing is charged or gated.
        let mut free = Player::new(0, 0);
        crate::engine::plow_at(&mut free, 6, true).expect("no C037, no cost");
        assert_eq!(free.supply.food, 0);
        assert_eq!(free.farm_fields(), 1);
    }

    #[test]
    fn c037_sowing_an_existing_field_never_charges() {
        let mut player = Player::new(0, 0);
        player.field_tile_food_cost_per_tile = 1;
        player.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.grain = 1;
        crate::engine::sow(
            &mut player,
            &[crate::engine::Plant {
                cell: 3,
                crop: Crop::Grain,
                extra: false,
            }],
        )
        .expect("sowing itself is not a tile placement");
        assert_eq!(player.supply.food, 0, "no new tile, no C037 payment");
        assert!(matches!(
            player.farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ));
    }
    #[test]
    fn c037_charges_actual_d001_zigzag_tile_and_skips_unaffordable_optional_plow() {
        let set=card_set_for_game(2,true);
        let mut hands=vec![vec![ID.to_owned(),"D001".to_owned()],Vec::new()];
        for kind in [CardKind::Occupation,CardKind::MinorImprovement] {
            let mut pool=set.definitions.iter().filter(|card|card.kind==kind&&!matches!(card.id.as_str(),ID|"D001"));
            for hand in &mut hands {
                let have=hand.iter().filter(|id|set.definition(id).is_some_and(|card|card.kind==kind)).count();
                hand.extend(pool.by_ref().take(7-have).map(|card|card.id.clone()));
            }
        }
        let mut game=Game::with_cards_and_hands_with_start_player(
            Config {players:2,seed:3716,additional_action_space_enabled:false},set,hands,0
        ).unwrap();
        let work=|g:&mut Game,space,detail|g.apply(Action {space,detail}).unwrap();
        work(&mut game,Space::MeetingPlace,Detail::PlayMinor {card_id:ID.into()});
        for space in [Space::Fishing,Space::Forest,Space::ClayPit] {work(&mut game,space,Detail::None);}
        assert_eq!(game.public.players[0].field_tile_food_cost_per_tile,1);
        for cell in [1,2,7] {
            work(&mut game,Space::Farmland,Detail::Plow {cell});
            work(&mut game,Space::Forest,Detail::None);
            if cell==7 {
                work(&mut game,Space::Fishing,Detail::None);
                work(&mut game,Space::ClayPit,Detail::None);
            } else {
                work(&mut game,Space::DayLaborer,Detail::None);
                work(&mut game,Space::Fishing,Detail::None);
            }
        }
        assert_eq!(game.public.round,5);
        let before=game.public.players[0].clone();
        assert_eq!(before.farm_fields(),3);
        assert_eq!(before.supply.food,0);
        assert!(crate::pass_left_special_ops::zigzag_plow_candidates(&before).contains(&8));
        let mut poor=game.clone();
        work(&mut poor,Space::MajorImprovement,Detail::PlayMinor {card_id:"D001".into()});
        assert_eq!(poor.public.players[0].farm_fields(),3);
        assert_eq!(poor.public.players[0].supply.food,0);
        assert_eq!(poor.public.players[0].supply.wood,before.supply.wood-1);
        assert!(poor.cards.hands[1].iter().any(|card|card=="D001"));
        assert_eq!(Game::load_json(&poor.save_json().unwrap()).unwrap().public,poor.public);
        work(&mut game,Space::DayLaborer,Detail::None);
        work(&mut game,Space::Forest,Detail::None);
        let before=game.public.players[0].supply.clone();
        work(&mut game,Space::MajorImprovement,Detail::PlayMinor {card_id:"D001".into()});
        assert_eq!(game.public.players[0].farm_fields(),4);
        assert_eq!(game.public.players[0].supply.food,before.food-1);
        assert_eq!(game.public.players[0].supply.wood,before.wood-1);
        assert!(game.cards.hands[1].iter().any(|card|card=="D001"));
        assert_eq!(Game::load_json(&game.save_json().unwrap()).unwrap().public,game.public);
    }

}
