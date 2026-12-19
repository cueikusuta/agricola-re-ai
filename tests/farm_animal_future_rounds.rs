//! #2283 vocabulary regression. B157 itself is deliberately not registered.
//!
//! https://agricola.cloudfree.jp/cardlist_en/ (B157): each of the next N round
//! spaces, not a single delivery N rounds later. The Lookout appendix p. 3
//! truncates a future placement at the last remaining space:
//! https://www.lookout-spiele.de/upload/en_agricolare.html_Appendix_Agricola-RE_EN.pdf#page=3
//! Compare boardgame.io's scoped in-turn stages:
//! https://github.com/boardgameio/boardgame.io/blob/main/docs/documentation/stages.md
//! Keep authorization in the existing free-action window; do not import its
//! turn/stage scheduler. Agrícola's existing round-delivery ledger owns timing.
use agricola_re_ai::cards::{
    card_set_for_game, AnytimeActionKind, AnytimeSpec, AnytimeWindowKind, CardDefinition,
    CardEffect, CardKind, CommitBoundary, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, AnimalPlan, AnytimePayload, Detail, FreeAction};
use agricola_re_ai::future_delivery_ops::{FarmAnimalSource, SpeciesOffsetSchedule};
use agricola_re_ai::model::{Animal, Config, Game, Good, RoundSpacePayload, Space};

const TEST_CARD: &str = "Z2283";
fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn test_game() -> Game {
    let mut set = card_set_for_game(2, true);
    assert!(set.definition("B157").is_none());
    set.definitions.push(CardDefinition {
        id: TEST_CARD.into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        use_limit: None,
        post_play: PostPlayDestination::PlayedArea,
        effects: vec![
            CardEffect::Anytime(AnytimeSpec {
                allowed_windows: vec![AnytimeWindowKind::OwnTurnBeforeWork],
                frequency: Default::default(),
                commit_boundary: CommitBoundary::HardCommitImmediate,
                triggers_downstream: false,
                action: AnytimeActionKind::FarmAnimalForFutureRounds {
                    rounds_by_species: SpeciesOffsetSchedule {
                        sheep_offset: 3,
                        boar_offset: 5,
                        cattle_offset: 7,
                    },
                    good: Good::Food,
                    amount: 1,
                },
            }),
            CardEffect::StartRoundCollectOwnRoundSpace,
        ],
    });
    let mut hands = vec![vec![TEST_CARD.into()], vec![]];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        let mut definitions = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && c.id != TEST_CARD);
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(definitions.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    let mut game =
        Game::with_cards_and_hands_with_start_player(Config::default(), set, hands, 0).unwrap();
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: TEST_CARD.into(),
        },
    })
    .unwrap();
    game
}

fn filler(game: &mut Game) {
    let available = game.available_spaces();
    let space = [
        Space::DayLaborer,
        Space::Fishing,
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
    ]
    .into_iter()
    .find(|s| available.contains(s))
    .unwrap();
    game.apply(work(space)).unwrap();
}

fn pay(animal: Animal, source: FarmAnimalSource) -> FreeAction {
    FreeAction::CardAnytime {
        card_id: TEST_CARD.into(),
        effect_index: 0,
        payload: AnytimePayload::PayFarmAnimal { source, animal },
    }
}

#[test]
fn one_real_farm_sheep_reserves_each_of_the_next_three_spaces_and_replays() {
    let mut game = test_game();
    while game.public.active_player != 0 || !game.available_spaces().contains(&Space::SheepMarket) {
        assert!(game.public.round <= 4);
        filler(&mut game);
    }
    assert!(game.legal_anytime_actions(0).is_empty());
    let pile = game.public.animal_accumulations[&Space::SheepMarket];
    game.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            pet: true,
            ..AnimalPlan::discard_all(Animal::Sheep, pile - 1)
        }),
    })
    .unwrap();
    while game.public.active_player != 0 {
        filler(&mut game);
    }
    let r = game.public.round;
    let action = pay(Animal::Sheep, FarmAnimalSource::Pet);
    assert_eq!(game.legal_anytime_actions(0), [action.clone()]);
    let before = game.save_json().unwrap();
    assert!(game
        .apply_free(0, pay(Animal::Boar, FarmAnimalSource::Pet))
        .is_err());
    assert!(game
        .apply_free(0, pay(Animal::Sheep, FarmAnimalSource::UnfencedStable(14)))
        .is_err());
    assert_eq!(game.save_json().unwrap(), before);
    game.apply_free(0, action.clone()).unwrap();
    let player = &game.public.players[0];
    assert_eq!(player.pet, None);
    assert_eq!(
        player
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [r + 1, r + 2, r + 3]
    );
    for delivery in player.round_space_deliveries.values() {
        assert_eq!(delivery.len(), 1);
        assert_eq!(
            delivery[0].payload,
            RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1
            }
        );
    }
    assert!(game.legal_anytime_actions(0).is_empty());
    assert!(game.apply_free(0, action).is_err());
    let saved = game.save_json().unwrap();
    let mut restored = Game::load_json(&saved).unwrap();
    assert_eq!(restored.save_json().unwrap(), saved);
    while restored.public.round == r {
        filler(&mut restored);
    }
    assert!(!restored.public.players[0]
        .round_space_deliveries
        .contains_key(&(r + 1)));
    assert_eq!(restored.public.players[0].round_space_deliveries.len(), 2);
}

fn get_sheep() -> Game {
    let mut g = test_game();
    while g.public.active_player != 0 || !g.available_spaces().contains(&Space::SheepMarket) {
        assert!(g.public.round <= 4);
        filler(&mut g);
    }
    let pile = g.public.animal_accumulations[&Space::SheepMarket];
    g.apply(Action {
        space: Space::SheepMarket,
        detail: Detail::Animals(AnimalPlan {
            pet: true,
            ..AnimalPlan::discard_all(Animal::Sheep, pile - 1)
        }),
    })
    .unwrap();
    g
}

#[test]
fn late_round_availability_caps_last_delivery_and_never_charges_in_round_fourteen() {
    let mut late = get_sheep();
    while late.public.round < 13 || late.public.active_player != 0 {
        filler(&mut late);
    }
    assert_eq!(late.public.round, 13);
    let action = pay(Animal::Sheep, FarmAnimalSource::Pet);
    assert_eq!(late.legal_anytime_actions(0), [action.clone()]);
    let mut accept = late.clone();
    accept.apply_free(0, action.clone()).unwrap();
    assert_eq!(
        accept.public.players[0]
            .round_space_deliveries
            .keys()
            .copied()
            .collect::<Vec<_>>(),
        [14]
    );
    while late.public.round < 14 || late.public.active_player != 0 {
        filler(&mut late);
    }
    assert_eq!(late.public.round, 14);
    assert_eq!(late.public.players[0].pet, Some(Animal::Sheep));
    assert!(late.legal_anytime_actions(0).is_empty());
    let pre = late.save_json().unwrap();
    assert!(late.apply_free(0, action).is_err());
    assert_eq!(late.save_json().unwrap(), pre);
}
