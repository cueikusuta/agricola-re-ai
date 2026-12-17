use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Config, Crop, Game, Improvement, Space, Tile};
use agricola_re_ai::policy::{
    resolve_decision, CardChoiceDetails, DetailPolicy, GreedyPolicy, SimpleDetails,
};
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;

fn setup() -> Game {
    (0..32)
        .map(|seed| {
            Game::with_cards(
                Config {
                    seed,
                    ..Config::default()
                },
                card_set_for_game(2, true),
            )
            .unwrap()
        })
        .find(|game| game.available_spaces().contains(&Space::GrainUtilization))
        .expect("first-round Grain Utilization fixture")
}

#[test]
fn optional_bake_exchange_does_not_advertise_an_empty_automatic_bake() {
    let mut g = setup();
    let who = g.public.active_player;
    let p = &mut g.public.players[who];
    p.played_cards.push("D066".into());
    p.improvements.push(Improvement::Hearth4);
    p.supply.clay = 5;
    assert!(g.available_spaces().contains(&Space::GrainUtilization));
    assert!(g.legal_spaces().contains(&Space::GrainUtilization));
    let obs = g.observation(who).unwrap();
    let mut rng = ChaCha8Rng::seed_from_u64(902);
    let (choice, _) = resolve_decision(
        &obs,
        &[Space::GrainUtilization, Space::Fishing],
        &GreedyPolicy,
        &CardChoiceDetails,
        &mut rng,
        None,
    )
    .unwrap();
    assert_eq!(choice.space, Space::Fishing);
    for details in [&SimpleDetails as &dyn DetailPolicy, &CardChoiceDetails] {
        let o = g.observation(who).unwrap();
        assert!(details.produce(&o, Space::GrainUtilization).is_none());
    }
}

#[test]
fn automatic_sowing_obeys_each_fields_crop_restriction() {
    let mut g = setup();
    let who = g.public.active_player;
    let bean = 1;
    let ordinary = 2;
    let field = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let p = &mut g.public.players[who];
    p.farm[bean].tile = field;
    p.vegetable_only_fields.insert(bean);
    p.supply.grain = 1;
    assert!(!g.legal_spaces().contains(&Space::GrainUtilization));

    let p = &mut g.public.players[who];
    p.supply.vegetable = 1;
    p.farm[ordinary].tile = field;
    for details in [&SimpleDetails as &dyn DetailPolicy, &CardChoiceDetails] {
        let o = g.observation(who).unwrap();
        let action = details.produce(&o, Space::GrainUtilization).unwrap();
        match &action.detail {
            Detail::SowDetailed { plantings, .. } => {
                assert_eq!(plantings.len(), 2);
                assert_eq!(
                    (plantings[0].cell, plantings[0].crop),
                    (bean, Crop::Vegetable)
                );
                assert_eq!(
                    (plantings[1].cell, plantings[1].crop),
                    (ordinary, Crop::Grain)
                );
            }
            _ => panic!("expected a sowing detail"),
        }
        g.clone().apply(action).unwrap();
        let cultivation = details.produce(&o, Space::Cultivation).unwrap();
        let plants = match &cultivation.detail {
            Detail::Cultivate { plantings, .. } | Detail::CultivateTwo { plantings, .. } => {
                plantings
            }
            _ => panic!("expected a cultivation detail"),
        };
        assert!(plants
            .iter()
            .any(|plant| plant.cell == bean && plant.crop == Crop::Vegetable));
        assert!(!plants
            .iter()
            .any(|plant| plant.cell == bean && plant.crop == Crop::Grain));
    }
}
