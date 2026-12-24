use agricola_re_ai::cards::{card_set_for_game, CardKind, CardSet};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Crop, Observation, RoundCard, Space, Tile};
use agricola_re_ai::{Config, Game};
use Space::*;

struct Brew;
impl HarvestDetailPolicy for Brew {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        FeedingPlan {
            c063_brew: obs.player_id == 0,
            ..FeedingPlan::default()
        }
    }
}

fn collect(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn c063_control_set() -> CardSet {
    // Retain the exact C063-only control now that C098 has its own registered
    // field window. The combined, unfiltered deck is tested with C098.
    let mut set = card_set_for_game(2, true);
    set.definitions.retain(|card| card.id != "C098");
    set
}

fn before_first_harvest(set: CardSet, plant: bool, no_food_reserve: bool) -> Game {
    assert!(set.definition("C063").is_some());
    assert!(set.definition("C098").is_none());
    let professions: Vec<_> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .take(14)
        .map(|c| c.id.as_str())
        .collect();
    let minors: Vec<_> = std::iter::once("C063")
        .chain(
            set.definitions
                .iter()
                .filter(|c| c.kind == CardKind::MinorImprovement && c.id != "C063")
                .map(|c| c.id.as_str())
                .take(13),
        )
        .collect();
    let hands: Vec<Vec<String>> = (0..2)
        .map(|seat| {
            (7 * seat..7 * seat + 7)
                .flat_map(|i| [professions[i].into(), minors[i].into()])
                .collect()
        })
        .collect();
    let mut g = (0..32)
        .find_map(|seed| {
            let g = Game::with_cards_and_hands_with_start_player(
                Config {
                    players: 2,
                    seed,
                    ..Config::default()
                },
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            g.public
                .revealed
                .iter()
                .chain(g.hidden_round_deck.iter().rev())
                .take(3)
                .any(|r| *r == RoundCard::GrainUtilization)
                .then_some(g)
        })
        .unwrap();

    let field_action = if plant {
        Action {
            space: GrainUtilization,
            detail: Detail::Sow {
                plantings: vec![Plant {
                    cell: 10,
                    crop: Crop::Grain,
                    extra: false,
                }],
                bake: 0,
            },
        }
    } else {
        Action {
            space: Farmland,
            detail: Detail::Plow { cell: 11 },
        }
    };
    for action in [
        collect(if no_food_reserve {
            MeetingPlace
        } else {
            DayLaborer
        }),
        collect(Fishing),
        Action {
            space: Farmland,
            detail: Detail::Plow { cell: 10 },
        },
        collect(ReedBank),
        collect(Forest),
        collect(Fishing),
        collect(GrainSeeds),
        collect(ReedBank),
        collect(ClayPit),
        collect(Fishing),
        Action {
            space: MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C063".into(),
            },
        },
        collect(ReedBank),
        field_action,
        collect(Fishing),
        collect(if no_food_reserve { ClayPit } else { DayLaborer }),
    ] {
        g.apply(action).unwrap();
    }
    assert_eq!((g.public.round, g.public.active_player), (4, 1));
    g
}

fn before_supply_shortage(set: CardSet) -> Game {
    let mut g = before_first_harvest(set, true, true);
    g.apply(collect(ReedBank)).unwrap();
    for round in 5..=8 {
        assert_eq!(g.public.round, round);
        for space in [Forest, Fishing, ClayPit, ReedBank] {
            g.apply(collect(space)).unwrap();
        }
    }
    assert_eq!(g.public.round, 9);
    assert_eq!(g.public.players[0].supply.grain, 0);
    assert_eq!(g.public.players[0].farm[10].tile, grain(1));
    for space in [DayLaborer, Fishing, Forest] {
        g.apply(collect(space)).unwrap();
    }
    g
}

fn grain(remaining: u8) -> Tile {
    Tile::Field {
        crop: Some(Crop::Grain),
        remaining,
    }
}

fn loaded_bytes(g: &Game) -> Game {
    let bytes = g.save_json().unwrap();
    let action_log = g.log.events.clone();
    let loaded = Game::load_json(&bytes).unwrap();
    assert_eq!(loaded.save_json().unwrap(), bytes);
    assert_eq!(loaded.log.events, action_log);
    loaded
}

#[test]
fn both_grains_pay_once_for_food_and_earned_points_not_printed_points() {
    let mut g = before_first_harvest(c063_control_set(), true, false);
    let before = loaded_bytes(&g);
    assert_eq!(before.public.players[0].farm[10].tile, grain(3));
    assert_eq!(before.public.players[0].supply.grain, 0);
    assert_eq!(g.card_set.definition("C063").unwrap().points, 0);
    let mut declined = before;
    declined.apply(collect(ReedBank)).unwrap();
    g.apply_with_harvest_policy(collect(ReedBank), &Brew)
        .unwrap();

    assert_eq!(g.public.round, 5);
    let paid = &g.public.players[0];
    let unpaid = &declined.public.players[0];
    assert_eq!(paid.card_points, unpaid.card_points);
    assert_eq!(paid.bonus_points, unpaid.bonus_points + 2);
    assert_eq!(paid.supply.food, unpaid.supply.food + 4);
    assert_eq!(paid.supply.grain + 1, unpaid.supply.grain);
    assert_eq!(paid.farm[10].tile, grain(1));
    assert_eq!(unpaid.farm[10].tile, grain(2));
    assert_eq!(g.public.players[1], declined.public.players[1]);
    let score = agricola_re_ai::score::score_with_cards(agricola_re_ai::score::ScoringInput::new(paid, g.cards.hands[paid.id].len()), &g.card_set);
    assert_eq!(score.categories["cards"], 0);
    assert_eq!(score.categories["bonus_points"], 2);
    g.validate().unwrap();
    loaded_bytes(&g);
}

#[test]
fn no_field_and_no_supply_preserve_the_unpaid_resources_and_replay() {
    let set = c063_control_set();
    let mut no_field = before_first_harvest(set.clone(), false, false);
    let mut no_field_declined = no_field.clone();
    assert_eq!(no_field.public.players[0].supply.grain, 1);
    no_field_declined.apply(collect(ReedBank)).unwrap();
    no_field
        .apply_with_harvest_policy(collect(ReedBank), &Brew)
        .unwrap();
    assert_eq!(no_field.public, no_field_declined.public);
    loaded_bytes(&no_field);

    let mut no_supply = before_supply_shortage(set);
    let mut no_supply_declined = no_supply.clone();
    no_supply_declined.apply(collect(ReedBank)).unwrap();
    no_supply
        .apply_with_harvest_policy(collect(ReedBank), &Brew)
        .unwrap();
    let p = &no_supply.public.players[0];
    assert_eq!(no_supply.public.round, 10);
    assert_eq!(p.supply.grain, 0);
    assert_eq!((p.card_points, p.bonus_points), (0, 0));
    assert_eq!(p.farm[10].tile, grain(1));
    assert_eq!(p.begging, no_supply_declined.public.players[0].begging + 1);
    assert_eq!(
        p.supply.food,
        no_supply_declined.public.players[0].supply.food
    );
    assert_eq!(
        no_supply.public.players[1],
        no_supply_declined.public.players[1]
    );
    loaded_bytes(&no_supply);
}
