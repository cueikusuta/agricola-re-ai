//! Scenario tests for E132 野菜愛好家 (Veggie Lover).
//!
//! Occupation, cost 0, 0 VP.
//! Harvest: once per harvest, optionally pay 1 grain + 1 vegetable to gain 6
//! food. Scoring: convert up to 3 grain+vegetable pairs to 2 points each
//! (no double use of the same resource).

use agricola_re_ai::cards::{
    card_set_for_game, verified_band_e_cards, CardEffect, CardKind, end_game_bonus,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Config, Game, Observation, Player, Space};
use agricola_re_ai::validation::check_replay;

struct Seat0FeedingPolicy {
    seat0: FeedingPlan,
}

impl HarvestDetailPolicy for Seat0FeedingPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        if obs.player_id == 0 {
            self.seat0.clone()
        } else {
            FeedingPlan::default()
        }
    }
}

/// Seat 0's hand is seeded with E132 as its first occupation.
fn seeded_game() -> Game {
    let set = card_set_for_game(2, true);
    let mut occ_pool: Vec<String> = vec!["E132".into()];
    let mut minor_pool: Vec<String> = Vec::new();
    for c in &set.definitions {
        let id = c.id.as_str();
        if c.kind == CardKind::Occupation && id != "E132" {
            occ_pool.push(id.into());
        } else if c.kind == CardKind::MinorImprovement {
            minor_pool.push(id.into());
        }
    }
    let mut hands = vec![Vec::new(); 2];
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(occ_pool[seat * 7..(seat + 1) * 7].iter().cloned());
        hand.extend(minor_pool[seat * 7..(seat + 1) * 7].iter().cloned());
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 101,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("seeded game builds")
}

fn finish_round_with_fillers(game: &mut Game) {
    let start_round = game.public.round;
    let fillers = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::GrainSeeds,
        Space::DayLaborer,
    ];
    while game.public.round == start_round && !game.public.finished {
        for p in &mut game.public.players {
            if p.supply.food < 10 {
                p.supply.food = 10;
            }
        }
        let avail = game.available_spaces();
        let space = fillers
            .iter()
            .copied()
            .find(|s| avail.contains(s))
            .expect("filler space available");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("apply filler");
    }
}

fn advance_to_final_action_of_round(game: &mut Game, target_round: u8) {
    while game.public.round < target_round {
        finish_round_with_fillers(game);
    }
    assert_eq!(game.public.round, target_round);
    let fillers = [
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::Forest,
        Space::GrainSeeds,
    ];
    while !game.will_harvest_after_work() {
        let avail = game.available_spaces();
        let space = fillers
            .iter()
            .copied()
            .find(|s| avail.contains(s))
            .expect("filler space available");
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .expect("advance within target round");
    }
}

#[test]
fn e132_registered_in_band_e() {
    let set = agricola_re_ai::cards::CardSet {
        definitions: verified_band_e_cards(),
    };
    let card = set.definition("E132").expect("E132 in band e");
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);
    assert_eq!(
        card.post_play,
        agricola_re_ai::cards::PostPlayDestination::PlayedArea
    );
    assert!(card
        .effects
        .iter()
        .any(|e| matches!(e, CardEffect::EndGameBonus { .. })));
}

#[test]
fn e132_scoring_grain_vegetable_pairs_to_points() {
    let set = agricola_re_ai::cards::CardSet {
        definitions: verified_band_e_cards(),
    };
    let points = |grain: u32, vegetable: u32| -> i32 {
        let mut player = Player::new(0, 0);
        player.supply.grain = grain;
        player.supply.vegetable = vegetable;
        player.played_cards.push("E132".into());
        end_game_bonus(&set, &player)
    };
    assert_eq!(points(1, 1), 2, "1 pair = 2pts");
    assert_eq!(points(2, 2), 4, "2 pairs = 4pts");
    assert_eq!(points(3, 3), 6, "3 pairs = 6pts");
    assert_eq!(points(5, 5), 6, "cap at 3 pairs = 6pts");
    assert_eq!(points(3, 1), 2, "limited by the scarcer resource");
    assert_eq!(points(0, 3), 0, "no grain = 0 points");
    assert_eq!(points(3, 0), 0, "no vegetable = 0 points");
}

#[test]
fn e132_harvest_grain_vegetable_to_food() {
    let mut game = seeded_game();
    // Play E132 (occupation, cost 0).
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E132".into(),
        },
    })
    .expect("play E132");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|c| c == "E132"),
        "E132 in played area"
    );
    check_replay(&game).expect("replay matches after playing E132");

    advance_to_final_action_of_round(&mut game, 4);
    let p0 = &mut game.public.players[0];
    let family = p0.family;
    p0.supply.grain = 2;
    p0.supply.vegetable = 2;
    p0.supply.food = 10;
    game.public.players[1].supply.food = 10;

    let policy = Seat0FeedingPolicy {
        seat0: FeedingPlan {
            e132_convert: true,
            ..Default::default()
        },
    };
    let last_action = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    game.apply_with_harvest_policy(last_action.clone(), &policy)
        .expect("harvest with E132 exchange");
    let s = &game.public.players[0].supply;
    assert_eq!(s.grain, 1, "1 grain paid");
    assert_eq!(s.vegetable, 1, "1 vegetable paid");
    // food = 10 - feeding(2 per adult, newborns=0) + 6 exchange
    assert_eq!(
        s.food,
        10u32.saturating_sub((family as u32) * 2) + 6,
        "6 food gained from the exchange"
    );
}

#[test]
fn e132_harvest_declines_without_resources() {
    let mut game = seeded_game();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "E132".into(),
        },
    })
    .expect("play E132");
    advance_to_final_action_of_round(&mut game, 4);
    let p0 = &mut game.public.players[0];
    p0.supply.grain = 0;
    p0.supply.vegetable = 2;
    p0.supply.food = 10;
    game.public.players[1].supply.food = 10;

    let policy = Seat0FeedingPolicy {
        seat0: FeedingPlan {
            e132_convert: true,
            ..Default::default()
        },
    };
    let last_action = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    game.apply_with_harvest_policy(last_action.clone(), &policy)
        .expect("harvest declines when unaffordable");
    let s = &game.public.players[0].supply;
    assert_eq!(s.grain, 0, "no grain to pay");
    assert_eq!(s.vegetable, 2, "no vegetable paid");
}
