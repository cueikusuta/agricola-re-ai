//! D061: a normally played, planted card field counts alongside farm tiles.
#[path = "support/card_deal.rs"]
mod card_deal;

use agricola_re_ai::card_field::CardFieldCrop;
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{card_field_sow_cell, Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Space, Tile};
use card_deal::{explicit_hands_from_deck, minimal_deck_from_pool};

fn plain(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn run(plant_card: bool) {
    let pool = card_set_for_game(2, true);
    // D025's production deal projection provides a minor-improvement slot;
    // only its already-supported field role is used, not any other role.
    let deck = minimal_deck_from_pool(&pool, 2, &["D061", "D025"]);
    let hands = explicit_hands_from_deck(&deck, 2, &[&["D061", "D025"], &[]]);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        deck,
        hands,
        0,
    )
    .unwrap();
    let mut sown = false;
    for _ in 0..160 {
        let legal = game.legal_spaces();
        let p = &game.public.players[0];
        let last = game
            .public
            .work_quota
            .iter()
            .zip(&game.public.workers_placed)
            .map(|(&quota, &placed)| quota - placed)
            .sum::<u8>()
            == 1;
        let harvest = matches!(game.public.round, 4 | 7 | 9 | 11 | 13 | 14);
        if sown && last && harvest {
            let field = &p.card_fields[0];
            assert_eq!(field.spec.card_id, "D025");
            assert_eq!(field.spec.counts_as_fields, 1);
            if plant_card {
                let crop = field.slots[0].as_ref().unwrap();
                assert_eq!(crop.crop, CardFieldCrop::Grain);
                assert_eq!(crop.remaining, 3);
            } else {
                assert!(field.slots[0].is_none());
            }
            assert_eq!(
                p.farm
                    .iter()
                    .filter(|cell| matches!(
                        cell.tile,
                        Tile::Field {
                            crop: Some(Crop::Grain),
                            remaining: 3
                        }
                    ))
                    .count(),
                2
            );
            assert!(p.supply.food >= 4);
            let action = plain(
                [
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::GrainSeeds,
                    Space::WesternQuarry,
                ]
                .into_iter()
                .find(|space| legal.contains(space))
                .expect("non-food final placement"),
            );
            let food_before = p.supply.food;
            let bonus = if plant_card { 2 } else { 0 };
            let before_hash = game.state_hash();
            let preview = game.preview_harvest(&action, None).unwrap();
            assert_eq!(preview.players[0].supply.food, food_before + bonus);
            assert_eq!(game.state_hash(), before_hash, "preview does not commit");
            game.apply(action).unwrap();
            assert_eq!(game.public.players[0].supply.food, food_before + bonus - 4);
            let saved = game.save_json().unwrap();
            let restored = Game::load_json(&saved).unwrap();
            assert_eq!(restored.state_hash(), game.state_hash());
            assert_eq!(restored.integrity_hash(), game.integrity_hash());
            return;
        }

        let active = game.public.active_player;
        let player = &game.public.players[active];
        let farm_fields = player
            .farm
            .iter()
            .filter(|cell| matches!(cell.tile, Tile::Field { .. }))
            .count();
        let unplayed_minor = ["D061", "D025"]
            .into_iter()
            .find(|id| !player.played_cards.iter().any(|played| played.as_str() == *id));
        // Reserve actual placements for setup until both cards, two fields,
        // grain, and food are ready. Never keep revisiting Meeting Place
        // after both cards have been played.
        let action = if active == 0
            && harvest
            && player.supply.food < 4
            && legal.contains(&Space::DayLaborer)
        {
            plain(Space::DayLaborer)
        } else if let Some(id) =
            unplayed_minor.filter(|_| active == 0 && legal.contains(&Space::MeetingPlace))
        {
            Action {
                space: Space::MeetingPlace,
                detail: Detail::PlayMinor {
                    card_id: id.into(),
                },
            }
        } else if active == 0 && farm_fields < 2 && legal.contains(&Space::Farmland) {
            Action {
                space: Space::Farmland,
                detail: Detail::Plow {
                    cell: game.detail_hints(Space::Farmland).plow_cells[0],
                },
            }
        } else if active == 0
            && !sown
            && player.supply.grain < 3
            && legal.contains(&Space::GrainSeeds)
        {
            plain(Space::GrainSeeds)
        } else if active == 0
            && !sown
            && farm_fields == 2
            && player.supply.grain >= 3
            && player.played_cards.iter().any(|id| id == "D061")
            && player.card_fields.len() == 1
            && player.supply.food >= 4
            && !(last && harvest)
            && legal.contains(&Space::GrainUtilization)
        {
            let mut plantings: Vec<_> = game
                .detail_hints(Space::GrainUtilization)
                .sow_fields
                .into_iter()
                .filter(|&cell| cell < 15)
                .map(|cell| Plant {
                    cell,
                    crop: Crop::Grain,
                    extra: false,
                })
                .collect();
            assert_eq!(plantings.len(), 2);
            if plant_card {
                plantings.push(Plant {
                    cell: card_field_sow_cell(0, 0),
                    crop: Crop::Grain,
                    extra: false,
                });
            }
            sown = true;
            Action {
                space: Space::GrainUtilization,
                detail: Detail::Sow { plantings, bake: 0 },
            }
        } else if active == 0
            && player.supply.food < 6
            && legal.contains(&Space::DayLaborer)
        {
            plain(Space::DayLaborer)
        } else if active == 0 && player.supply.food < 6 && legal.contains(&Space::Fishing) {
            plain(Space::Fishing)
        } else {
            plain(
                [
                    Space::Forest,
                    Space::ClayPit,
                    Space::ReedBank,
                    Space::Fishing,
                    Space::DayLaborer,
                    Space::GrainSeeds,
                ]
                .into_iter()
                .find(|space| legal.contains(space))
                .unwrap_or_else(|| {
                    panic!(
                        "no ordinary placement: round={} active={} finished={} sown={} fields={} hand={:?} legal={:?}",
                        game.public.round, active, game.public.finished, sown, farm_fields,
                        game.cards.hands[active], legal
                    )
                }),
            )
        };
        game.apply(action).unwrap();
        assert!(!game.has_pending());
    }
    panic!("did not reach the actual harvest with the prepared grain fields");
}

#[test]
fn d061_counts_two_farm_fields_and_one_planted_card_field() {
    run(true);
}

#[test]
fn d061_does_not_count_an_unplanted_card_field() {
    run(false);
}
