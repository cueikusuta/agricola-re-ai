//! E005 夜の戦利品 (Night Loot): take 2 different building resources from
//! accumulation spaces, pay 2 food, and pass left. Invalid selections fail
//! closed without mutating the state.
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, Good, Player, Space};
use agricola_re_ai::pass_left_special_ops::{
    apply_e005_night_loot_auto, apply_e005_night_loot_selected,
};
use agricola_re_ai::pending::Transition;
use std::collections::BTreeMap;

const CARD: &str = "E005";

fn minor(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    }
}

fn game_with_e005() -> Game {
    let set = card_set_for_game(2, true);
    (0..512)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                ..Config::default()
            };
            let dealt = Game::with_cards(config.clone(), set.clone()).unwrap();
            dealt.cards.hands[0]
                .iter()
                .any(|id| id == CARD)
                .then(|| {
                    Game::with_cards_and_hands_with_start_player(
                        config,
                        set.clone(),
                        dealt.cards.hands,
                        0,
                    )
                    .unwrap()
                })
        })
        .expect("E005 must appear in an ordinary dealt hand for seat 0")
}

fn assert_passed_left(game: &Game, owner: usize) {
    let recipient = (owner + 1) % game.config.players;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        assert_eq!(
            hand.iter().any(|id| id == CARD),
            seat == recipient,
            "E005 must pass to the left neighbour at seat {recipient}"
        );
    }
    assert!(game
        .public
        .players
        .iter()
        .all(|p| p.played_cards.iter().all(|id| id != CARD)));
    game.validate().unwrap();
}

fn assert_replays(game: &Game) {
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.log.events, game.log.events);
}

fn distinct_types(accumulations: &BTreeMap<Space, u32>) -> usize {
    let mut seen = std::collections::BTreeSet::new();
    for (&space, &stock) in accumulations {
        if stock >= 1 {
            if let Some((good, _)) = space.accumulation_for(2) {
                if matches!(
                    good,
                    Good::Wood | Good::Clay | Good::Reed | Good::Stone
                ) {
                    seen.insert(good);
                }
            }
        }
    }
    seen.len()
}

#[test]
fn e005_real_play_takes_two_distinct_resources_and_passes_left() {
    let mut game = game_with_e005();
    assert_eq!(game.public.round, 1);
    assert_eq!(game.public.active_player, 0);
    assert!(game.cards.hands[0].iter().any(|id| id == CARD));
    assert!(game.available_spaces().contains(&Space::MeetingPlace));
    let before = game.public.players[0].supply.clone();
    assert!(before.food >= 2);
    let before_acc = game.public.accumulations.clone();
    assert!(distinct_types(&before_acc) >= 2);

    let priority = [Good::Stone, Good::Reed, Good::Clay, Good::Wood];
    let expected: Vec<Good> = priority
        .iter()
        .copied()
        .filter(|&good| {
            before_acc.iter().any(|(&space, &stock)| {
                stock >= 1
                    && space
                        .accumulation_for(2)
                        .is_some_and(|(space_good, _)| space_good == good)
            })
        })
        .take(2)
        .collect();
    assert_eq!(expected.len(), 2);

    let transition = game.apply_with_decisions(minor(CARD)).unwrap();
    assert!(matches!(transition, Transition::Completed));
    let after = game.public.players[0].supply.clone();
    assert_eq!(after.food, before.food - 2, "E005 costs 2 food");
    let mut gained = 0u32;
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        let delta = after.get(good) - before.get(good);
        let wanted = u32::from(expected.contains(&good));
        assert_eq!(delta, wanted, "{good:?} delta");
        gained += delta;
    }
    assert_eq!(gained, 2, "exactly two distinct building resources gained");
    assert_eq!(after.grain, before.grain);
    assert_eq!(after.vegetable, before.vegetable);
    for (space, stock) in &before_acc {
        let after_stock = game
            .public
            .accumulations
            .get(space)
            .copied()
            .unwrap_or(0);
        let touched = expected.iter().any(|&good| {
            space
                .accumulation_for(2)
                .is_some_and(|(space_good, _)| space_good == good)
        });
        if touched {
            assert_eq!(after_stock, stock.saturating_sub(1), "{space:?} decremented");
        } else {
            assert_eq!(after_stock, *stock, "{space:?} untouched");
        }
    }
    assert!(game
        .public
        .accumulations
        .values()
        .all(|&stock| stock >= 1));
    assert_passed_left(&game, 0);
    assert_replays(&game);
}

#[test]
fn e005_rejects_play_without_two_distinct_types_or_enough_food() {
    // Fewer than two distinct building resource types.
    let mut game = game_with_e005();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.players[0].supply.food = 5;
    let before = game.save_json().unwrap();
    assert!(game.apply_with_decisions(minor(CARD)).is_err());
    assert_eq!(game.save_json().unwrap(), before);

    // Insufficient food (cost 2, only 1 available).
    let mut game = game_with_e005();
    game.public.accumulations.clear();
    game.public.accumulations.insert(Space::Forest, 3);
    game.public.accumulations.insert(Space::ClayPit, 1);
    game.public.players[0].supply.food = 1;
    let before = game.save_json().unwrap();
    assert!(game.apply_with_decisions(minor(CARD)).is_err());
    assert_eq!(game.save_json().unwrap(), before);
}

#[test]
fn e005_explicit_selection_rejects_same_type_missing_stock_and_non_building() {
    let mut player = Player::new(0, 0);
    let mut acc = BTreeMap::from([
        (Space::Forest, 3u32),
        (Space::ClayPit, 1u32),
        (Space::ReedBank, 0u32),
    ]);
    let before_acc = acc.clone();

    // Same resource twice.
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Wood], 2)
            .is_err()
    );
    // Non-building resource.
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Food], 2)
            .is_err()
    );
    // Wrong count.
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood], 2).is_err()
    );
    assert!(apply_e005_night_loot_selected(
        &mut player,
        &mut acc,
        2,
        &[Good::Wood, Good::Clay, Good::Reed],
        2
    )
    .is_err());
    // Resource with no stock on accumulation spaces.
    assert!(apply_e005_night_loot_selected(
        &mut player,
        &mut acc,
        2,
        &[Good::Wood, Good::Stone],
        2
    )
    .is_err());
    assert!(
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Reed], 2)
            .is_err()
    );
    assert_eq!(acc, before_acc, "rejected selections must not mutate");
    assert_eq!(player.supply.wood, 0);
    assert_eq!(player.supply.clay, 0);
    assert_eq!(player.supply.reed, 0);

    // Auto-selection also fails closed when fewer than two types have stock.
    let mut low_acc = BTreeMap::from([(Space::Forest, 3u32), (Space::ReedBank, 0u32)]);
    let before_low = low_acc.clone();
    assert!(apply_e005_night_loot_auto(&mut player, &mut low_acc, 2, 2).is_err());
    assert_eq!(low_acc, before_low);
    assert_eq!(player.supply.wood, 0);

    // Valid explicit selection takes 1 each from the stocked spaces.
    let taken =
        apply_e005_night_loot_selected(&mut player, &mut acc, 2, &[Good::Wood, Good::Clay], 2)
            .unwrap();
    assert_eq!(taken.len(), 2);
    assert_eq!(player.supply.wood, 1);
    assert_eq!(player.supply.clay, 1);
    assert_eq!(acc[&Space::Forest], 2);
    assert_eq!(acc[&Space::ClayPit], 0);
    assert_eq!(acc[&Space::ReedBank], 0);
}
