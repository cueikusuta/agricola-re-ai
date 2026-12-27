//! C132 こけら葺き職人 (Timber Shingle Maker) scenario tests driven through the
//! real engine renovation path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/C132.json`): 石の家へ改築したとき、部屋1つにつき個人ストックから
//! 木材1を置いてもよい。終了時、木材が置かれた石の家の部屋1つにつき1点。3人以上のカード。
//!
//! The card sets `timber_shingle_maker` when played (Passive
//! TimberShingleMaker, covered in `cards::presets`), the renovation into a
//! stone house spends 1 wood from the personal supply onto each room, and the
//! end-game bonus scores 1 per stone-house room that carries wood.

use crate::cards::{card_set_for_game, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, House, Space, Tile};
use crate::pending::{PendingResolution, Transition};

const CARD: &str = "C132";

fn c132_game() -> Game {
    let mut set: CardSet = card_set_for_game(3, true);
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            crate::cards::new_mechanism_card_definitions(3)
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    let mut hands: Vec<Vec<String>> = vec![vec![]; 3];
    hands[0].push(CARD.to_owned());
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck: Vec<String> = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != CARD)
            .map(|card| card.id.clone())
            .collect();
        deck.sort();
        let mut deck = deck.into_iter();
        for hand in hands.iter_mut() {
            let fixed = hand
                .iter()
                .filter(|id| {
                    set.definition(id)
                        .is_some_and(|card| card.kind == kind)
                })
                .count();
            for id in deck.by_ref().take(7 - fixed) {
                hand.push(id);
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 132,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("C132 scenario game setup")
}

fn fill_turn(game: &mut Game) {
    use Space::*;
    let legal = game.legal_spaces();
    let space = [
        Fishing,
        DayLaborer,
        GrainSeeds,
        ClayPit,
        ReedBank,
        Forest,
        Grove,
        Hollow,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("a legal filler space exists");
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .expect("filler placement is legal");
}

fn play_c132(game: &mut Game) {
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: CARD.to_owned(),
        },
    })
    .expect("C132 must be playable at Lessons");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(
        game.public.players[0].timber_shingle_maker,
        "playing C132 sets the passive flag"
    );
}

fn resolve_chain(game: &mut Game, first: Option<PendingResolution>) {
    let mut resolution = first;
    for _ in 0..16 {
        let Some(res) = resolution.take() else {
            return;
        };
        match game
            .resolve_pending_and_resume(res)
            .expect("renovation resolution succeeds")
        {
            Transition::Completed => return,
            Transition::Paused(pending) => {
                resolution = pending.kind.default_resolution();
                assert!(
                    resolution.is_some(),
                    "renovation chain paused on an undecidable step: {:?}",
                    pending.kind
                );
            }
        }
    }
    panic!("renovation chain did not converge");
}

/// Renovate seat 0 from a clay house to a stone house through the real House
/// Redevelopment action and return whether the wood landed on both rooms.
fn renovate_seat0_to_stone(game: &mut Game) {
    for _ in 0..400 {
        if game.public.active_player == 0
            && game.legal_spaces().contains(&Space::HouseRedevelopment)
        {
            break;
        }
        fill_turn(game);
    }
    assert_eq!(game.public.active_player, 0);
    assert!(game.legal_spaces().contains(&Space::HouseRedevelopment));
    let action = Action {
        space: Space::HouseRedevelopment,
        detail: Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![],
        },
    };
    match game
        .apply_with_decisions(action)
        .expect("the renovation is legal")
    {
        Transition::Completed => {}
        Transition::Paused(pending) => {
            let resolution = match pending.kind {
                crate::pending::PendingKind::Renovate { .. } => {
                    Some(PendingResolution::Renovate { confirmed: true })
                }
                _ => pending.kind.default_resolution(),
            };
            resolve_chain(game, resolution);
        }
    }
}

fn room_cells_with_wood(player: &crate::model::Player) -> usize {
    player
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Room) && cell.wood_on_room > 0)
        .count()
}

#[test]
fn c132_stone_renovation_places_one_wood_per_room_from_supply() {
    let mut game = c132_game();
    play_c132(&mut game);

    let rooms = game.public.players[0]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Room))
        .count();
    assert!(rooms >= 2, "the starting farm has two rooms");
    {
        let owner = &mut game.public.players[0];
        owner.house = House::Clay;
        owner.supply.stone = rooms as u32;
        owner.supply.reed = rooms as u32;
        owner.supply.wood = rooms as u32 + 1;
    }

    renovate_seat0_to_stone(&mut game);

    let owner = &game.public.players[0];
    assert_eq!(owner.house, House::Stone, "the renovation to stone completed");
    assert_eq!(
        room_cells_with_wood(owner),
        rooms,
        "each stone-house room carries 1 wood from the personal supply"
    );
    assert_eq!(
        owner.supply.wood, 1,
        "one wood per room was paid from the supply (started with rooms + 1)"
    );
}

#[test]
fn c132_stone_rooms_with_wood_score_one_each() {
    let set = crate::cards::new_mechanism_card_definitions(3);
    let set = CardSet { definitions: set };
    let mut player = crate::model::Player::new(0, 0);
    player.played_cards = vec![CARD.to_owned()];
    player.house = House::Stone;
    let rooms: Vec<usize> = player
        .farm
        .iter()
        .enumerate()
        .filter(|(_, cell)| matches!(cell.tile, Tile::Room))
        .map(|(index, _)| index)
        .collect();
    for &index in &rooms {
        player.farm[index].wood_on_room = 1;
    }
    assert_eq!(
        crate::cards::end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
        rooms.len() as i32,
        "one bonus point per stone-house room with wood"
    );
    player.house = House::Clay;
    assert_eq!(
        crate::cards::end_game_bonus(&set, crate::score::ScoringInput::new(&player, 0)),
        0,
        "clay-house rooms never score the C132 bonus"
    );
    let _ = Good::Wood;
}
