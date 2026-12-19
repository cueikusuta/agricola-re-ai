use agricola_re_ai::card_field::{sow_card_field, CardFieldCrop};
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Good, Space};
use agricola_re_ai::score::score_with_cards;
use agricola_re_ai::{Config, Game};

fn new_game() -> Game {
    let mut set = card_set_for_game(2, true);
    let template = set
        .definitions
        .iter_mut()
        .find(|c| c.kind == CardKind::Occupation)
        .unwrap();
    template.id = "B113".into();
    template.effects.clear();
    template.cost.clear();
    template.points = 0;
    let mut hands = vec![vec!["B113".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != "B113");
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                pool.by_ref()
                    .take(if seat == 0 && kind == CardKind::Occupation {
                        6
                    } else {
                        7
                    })
                    .map(|c| c.id.clone()),
            );
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 2,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn choose(option: usize) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupationChoice {
            card_id: "B113".into(),
            option,
        },
    }
}

#[test]
fn b113_ordinary_lesson_explicit_skip_grain_vegetable_and_replay() {
    let fresh = new_game();
    assert_eq!(
        fresh.detail_hints(Space::Lessons).b113_crop_options,
        vec![0, 1]
    );
    for unavailable in [2, 3] {
        let mut g = fresh.clone();
        let original = g.save_json().unwrap();
        assert!(g.apply(choose(unavailable)).is_err());
        assert_eq!(g.save_json().unwrap(), original);
    }
    let mut funded = fresh.clone();
    funded
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .unwrap();
    funded
        .apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
    assert_eq!(funded.public.active_player, 0);
    assert_eq!(
        funded.detail_hints(Space::Lessons).b113_crop_options,
        vec![0, 1, 2]
    );
    for (option, mut game, price, crop) in [
        (0, fresh.clone(), 0, None),
        (1, fresh, 1, Some(CardFieldCrop::Grain)),
        (2, funded, 3, Some(CardFieldCrop::Vegetable)),
    ] {
        let before_food = game.public.players[0].supply.get(Good::Food);
        game.apply(choose(option)).unwrap();
        let p = &game.public.players[0];
        assert_eq!(p.supply.get(Good::Food), before_food - price);
        assert_eq!(
            p.supply.get(Good::Grain),
            u32::from(crop == Some(CardFieldCrop::Grain))
        );
        assert_eq!(
            p.supply.get(Good::Vegetable),
            u32::from(crop == Some(CardFieldCrop::Vegetable))
        );
        assert_eq!(p.fields(), 1);
        assert_eq!(p.farm_fields(), 0);
        let saved = game.save_json().unwrap();
        let replayed = Game::load_json(&saved).unwrap();
        assert_eq!(replayed.save_json().unwrap(), saved);
        assert_eq!(replayed.public.players[0].card_fields, p.card_fields);
        if let Some(crop) = crop {
            // Sowing itself uses the existing field helper here. It does not
            // claim that the ordinary move parser already selects card slots.
            let mut planted = p.clone();
            let baseline = score_with_cards(p, &game.card_set);
            sow_card_field(&mut planted, "B113", 0, crop, false).unwrap();
            assert_eq!(
                planted.card_fields[0].crop_total(crop),
                if crop == CardFieldCrop::Grain { 3 } else { 2 }
            );
            let planted_score = score_with_cards(&planted, &game.card_set);
            assert_eq!(
                planted_score.categories["fields"],
                baseline.categories["fields"]
            );
            let category = if crop == CardFieldCrop::Grain {
                "grain"
            } else {
                "vegetables"
            };
            assert!(planted_score.categories[category] >= baseline.categories[category]);
            // A bare inventory with the seed removed must score below the same
            // inventory whose successfully planted B113 card holds the crops.
            let mut empty = planted.clone();
            empty.card_fields.clear();
            assert!(
                planted_score.categories[category]
                    > score_with_cards(&empty, &game.card_set).categories[category]
            );
        }
    }
}
