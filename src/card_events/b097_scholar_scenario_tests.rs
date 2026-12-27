//! B097 Scholar scenario tests (Issue #2742): at each round start the owner
//! living in a stone house may pay 1 food to play one occupation from hand,
//! or pay the normal cost to play one minor improvement from hand. The
//! round-start handler enqueues a ChooseAction reservation; the round
//! opening queues it as PendingKind::RoundSpace, and resolving it plays the
//! chosen hand card through the normal engine paths.

use crate::cards::{
    card_set_for_game, verified_round_start_cards, CardDefinition, CardKind, PostPlayDestination,
};
use crate::engine::Detail;
use crate::model::{Config, Game, Good, House};
use crate::pending::{PendingKind, PendingResolution, Transition};

const OCC_FIXTURE: &str = "TEST_B097_OCC";
const MIN_FIXTURE: &str = "TEST_B097_MINOR";

fn fixture_occupation() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: OCC_FIXTURE.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn fixture_minor() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: MIN_FIXTURE.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 1)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn b097_game(house: House, food: u32, wood: u32, hand: &[&str]) -> Game {
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 2742,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("B097 test game setup");
    let b097 = verified_round_start_cards()
        .into_iter()
        .find(|card| card.id == "B097")
        .expect("B097 must exist in verified_round_start_cards");
    let mut set = game.card_set.card_set().clone();
    if set.definition("B097").is_none() {
        set.definitions.push(b097);
    }
    set.definitions.push(fixture_occupation());
    set.definitions.push(fixture_minor());
    game.replace_card_set(set);
    game.cards
        .undealt
        .retain(|id| !hand.iter().any(|held| held == id));
    game.cards.hands[0] = hand.iter().map(|id| id.to_string()).collect();
    let owner = &mut game.public.players[0];
    owner.played_cards.push("B097".to_string());
    owner.house = house;
    owner.supply.food = food;
    owner.supply.wood = wood;
    game
}

fn resolve(detail: Option<Detail>) -> PendingResolution {
    PendingResolution::RoundSpace { entry: 0, detail }
}

#[test]
fn b097_stone_house_round_start_offers_and_plays_occupation_for_food() {
    let mut game = b097_game(House::Stone, 3, 0, &[OCC_FIXTURE, MIN_FIXTURE]);
    game.start_round().expect("advance to round 2");
    let pending = game.pending().expect("B097 offer queued at round start");
    assert_eq!(pending.player, 0);
    assert!(matches!(&pending.kind, PendingKind::RoundSpace { entries, .. } if entries.len() == 1));
    let outcome = game.resolve_pending_and_resume(resolve(Some(Detail::PlayOccupation {
        card_id: OCC_FIXTURE.to_owned(),
    })));
    assert!(outcome.is_ok(), "occupation branch accepted: {outcome:?}");
    assert_eq!(game.public.players[0].supply.food, 2, "exactly 1 food paid");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == OCC_FIXTURE));
    assert!(game.pending().is_none());
    let _ = Transition::Completed;
}

#[test]
fn b097_stone_house_round_start_plays_minor_at_normal_cost() {
    let mut game = b097_game(House::Stone, 3, 2, &[OCC_FIXTURE, MIN_FIXTURE]);
    game.start_round().expect("advance to round 2");
    assert!(game.pending().is_some(), "B097 offer queued");
    let outcome = game.resolve_pending_and_resume(resolve(Some(Detail::PlayMinor {
        card_id: MIN_FIXTURE.to_owned(),
    })));
    assert!(outcome.is_ok(), "minor branch accepted: {outcome:?}");
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "normal printed cost paid"
    );
    assert_eq!(game.public.players[0].supply.food, 3, "no occupation fee");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == MIN_FIXTURE));
}

#[test]
fn b097_declining_keeps_cards_food_and_consumes_the_offer() {
    let mut game = b097_game(House::Stone, 3, 2, &[OCC_FIXTURE, MIN_FIXTURE]);
    game.start_round().expect("advance to round 2");
    assert!(game.pending().is_some());
    let outcome = game.resolve_pending_and_resume(resolve(None));
    assert!(outcome.is_ok());
    assert_eq!(game.public.players[0].supply.food, 3);
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(
        game.cards.hands[0],
        vec![OCC_FIXTURE.to_owned(), MIN_FIXTURE.to_owned()]
    );
    assert!(game.pending().is_none());
}

#[test]
fn b097_without_stone_house_stays_dormant() {
    let mut game = b097_game(House::Clay, 3, 2, &[OCC_FIXTURE, MIN_FIXTURE]);
    for _ in 0..2 {
        game.start_round().expect("round opens");
        assert!(game.pending().is_none(), "no stone house, no offer");
        assert_eq!(game.public.players[0].supply.food, 3);
    }
    assert_eq!(game.cards.hands[0].len(), 2);
}

#[test]
fn b097_without_playable_hand_cards_stays_dormant() {
    // No food for the occupation branch and no wood for the minor branch.
    let mut game = b097_game(House::Stone, 0, 0, &[OCC_FIXTURE, MIN_FIXTURE]);
    game.start_round().expect("advance to round 2");
    assert!(game.pending().is_none(), "nothing playable, no offer");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.cards.hands[0].len(), 2);
}
