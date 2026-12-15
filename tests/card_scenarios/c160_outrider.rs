//! C160 先行騎手 (Outrider) — scenario tests through the real `Game` engine.
//!
//! Printed effect: 「最も新しく公開された（ラウンドスペースに配置された）
//! アクションスペースカードのアクションスペースを使用する前に、小麦1を得る。」
//! (before using the action space the most recently revealed round card
//! opened, gain 1 grain). The gain is mandatory, repeats on every use of
//! whichever space is newest at that moment, and belongs to the card's owner
//! even when somebody else uses the space.
//!
//! The fixture runs the real four-player experimental pool and swaps C160 into
//! seat 0's hand, so `Game::validate` (initial-distribution + card-partition
//! invariants) holds and the round-1 card is always a real stage-1 card.
//!
//! Spec: data/bga-card-specs/C160.json (bga_checked; trigger
//! `before_action_space_use`, mandatory, `frequency: per_use`, eligibility
//! 4 = yes / 2,3 = no). Contract: data/bga-card-tests/C160.json.
//!
//! Coverage:
//! - C160-normal: a sow that needs two grain succeeds with one in hand,
//!   because the newest space's grain arrives before the space resolves; the
//!   same action without the card is rejected and leaves the game untouched
//! - C160-not-newest-space: after round 2 reveals its own card, the round-1
//!   space pays nothing
//! - C160-repeat-each-round: the new round's space pays its owner again, and
//!   the grain is available to that space's own action
//! - C160-owner-only: another player's use still pays only the card's owner
//! - C160-basic-space-no-gain: a basic space is never "the newest revealed
//!   round card's space"
//! - C160-four-player-only: the printed 4+ restriction keeps the card out of
//!   the 2- and 3-seat experimental pools

use super::harness::Scenario;
use agricola_re_ai::cards::{card_set_for_game, CardKind, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, RoundCard, Space, Tile};

/// Every round card exactly once, with `next` as the next reveal. `start_round`
/// pops the LAST hidden card, so `next` goes to the back of the deck.
fn queue_next_reveal(game: &mut Game, next: RoundCard) {
    let mut deck: Vec<RoundCard> = RoundCard::ALL
        .into_iter()
        .filter(|card| !game.public.revealed.contains(card) && *card != next)
        .collect();
    deck.push(next);
    game.hidden_round_deck = deck;
}

/// Deal the real four-seat experimental pool and swap C160 into seat 0's
/// hand. A swap with another occupation keeps every seat at the printed 7+7
/// initial distribution, which `Game::validate` checks.
fn swap_c160_into_hand(game: &mut Game) {
    if game.cards.hands[0].iter().any(|id| id == "C160") {
        return;
    }
    // Seat 0's occupation to give away, kept in the same seat's kind balance.
    let occupation = |game: &Game, id: &String| {
        game.card_set
            .definition(id)
            .is_some_and(|card| card.kind == CardKind::Occupation)
    };
    let donor = game.cards.hands[0]
        .iter()
        .find(|id| occupation(game, id))
        .cloned()
        .expect("a fresh hand holds seven occupations");
    // Where C160 currently lives: another seat's hand, or the undealt pile.
    let mut source: Option<(usize, usize)> = None;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        if let Some(position) = hand.iter().position(|id| id == "C160") {
            source = Some((seat, position));
        }
    }
    match source {
        Some((seat, position)) => {
            game.cards.hands[seat][position] = donor.clone();
        }
        None => {
            let position = game
                .cards
                .undealt
                .iter()
                .position(|id| id == "C160")
                .expect("every card of the set has exactly one location");
            game.cards.undealt[position] = donor.clone();
        }
    }
    let slot = game.cards.hands[0]
        .iter()
        .position(|id| *id == donor)
        .expect("the donor is seat 0's card");
    game.cards.hands[0][slot] = "C160".to_owned();
}

/// A four-seat game on the real experimental pool, with C160 in seat 0's hand.
/// Round 1 is the game's own stage-1 reveal; `seed` picks which one.
fn four_player_game(seed: u64) -> Scenario {
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(4, true),
    )
    .expect("four-seat C160 fixture must build");
    swap_c160_into_hand(&mut game);
    game.validate().expect("fixture invariants must hold");
    game.public.active_player = 0;
    game.public.start_player = 0;
    // Later rounds and harvest rounds must not fail for an unrelated reason.
    for player in &mut game.public.players {
        player.supply.food = 5;
    }
    Scenario { game }
}

/// The seed whose round-1 card is Grain Utilization — the only stage-1 space
/// that can consume C160's grain within the same action.
fn grain_utilization_seed() -> u64 {
    (1..=400u64)
        .find(|seed| {
            four_player_game(*seed)
                .game
                .public
                .revealed
                .first()
                .copied()
                == Some(RoundCard::GrainUtilization)
        })
        .expect("a seed that reveals Grain Utilization in round 1")
}

fn grain_utilization_game() -> Scenario {
    four_player_game(grain_utilization_seed())
}

/// Move `card_id` from wherever the deal put it into `player`'s played area.
/// C160 prints zero points, so the card-score invariant needs no adjustment,
/// and removing it from its old zone keeps the one-location-per-card rule.
fn play(game: &mut Game, player: usize, card_id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|id| id != card_id);
    }
    game.cards.undealt.retain(|id| id != card_id);
    for seat in &mut game.public.players {
        seat.played_cards.retain(|id| id != card_id);
    }
    game.public.players[player]
        .played_cards
        .push(card_id.to_owned());
    game.cards
        .validate_in_game(game.card_set.as_ref(), &game.public.players)
        .expect("the played-card move must keep the running invariants");
}

/// Open the next round, revealing `next`.
fn open_round(game: &mut Game, next: RoundCard) {
    let round = game.public.round + 1;
    queue_next_reveal(game, next);
    game.start_round().expect("the next round must open");
    assert_eq!(game.public.round, round);
    assert_eq!(game.public.revealed.last().copied(), Some(next));
}

fn two_grain_sow() -> Detail {
    Detail::SowDetailed {
        plantings: vec![
            Plant {
                cell: 6,
                crop: Crop::Grain,
                extra: false,
            },
            Plant {
                cell: 11,
                crop: Crop::Grain,
                extra: false,
            },
        ],
        baking: vec![],
    }
}

fn is_planted_grain(tile: &Tile) -> bool {
    matches!(
        tile,
        Tile::Field {
            crop: Some(Crop::Grain),
            remaining: 3
        }
    )
}

/// Give seat 0 two empty fields and one grain. Cells 6 and 11 are adjacent to
/// each other and to the starting room group (0/5), so the farm stays a legal
/// connected layout.
fn prepare_sow_fixture(game: &mut Game) {
    for cell in [6, 11] {
        game.public.players[0].farm[cell].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    game.public.players[0].supply.grain = 1;
}

/// C160-normal: the newest revealed space publishes its grain BEFORE the
/// space's own action, so a sow that needs two grain can be paid for with one.
#[test]
fn c160_normal_grain_arrives_before_the_space_action() {
    let mut scenario = grain_utilization_game();
    let game = &mut scenario.game;
    prepare_sow_fixture(game);
    play(game, 0, "C160");

    game.apply(Action {
        space: Space::GrainUtilization,
        detail: two_grain_sow(),
    })
    .expect("the before-use grain must pay for the second sowing");
    assert!(
        is_planted_grain(&game.public.players[0].farm[6].tile)
            && is_planted_grain(&game.public.players[0].farm[11].tile),
        "both fields were sown, which needs C160's grain"
    );
    assert_eq!(game.public.players[0].supply.grain, 0);
}

/// C160-control: the identical action is rejected without the card, which is
/// what makes the case above meaningful.
#[test]
fn c160_without_the_card_the_same_sow_is_rejected() {
    let mut scenario = grain_utilization_game();
    let game = &mut scenario.game;
    prepare_sow_fixture(game);
    let before = game.state_hash();
    assert!(
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: two_grain_sow(),
        })
        .is_err(),
        "sowing two grain with one in hand must fail"
    );
    assert_eq!(
        game.state_hash(),
        before,
        "a rejected action must not touch the game"
    );
}

/// C160-not-newest-space: once round 2 reveals its own card, the round-1 space
/// is no longer the newest one and pays nothing.
#[test]
fn c160_not_newest_space_pays_nothing() {
    let mut scenario = grain_utilization_game();
    let game = &mut scenario.game;
    prepare_sow_fixture(game);
    play(game, 0, "C160");
    open_round(game, RoundCard::VegetableSeeds);
    let before = game.state_hash();

    assert!(
        game.apply(Action {
            space: Space::GrainUtilization,
            detail: two_grain_sow(),
        })
        .is_err(),
        "the older revealed space must not publish grain"
    );
    assert_eq!(game.state_hash(), before);
    assert_eq!(game.public.players[0].supply.grain, 1);
}

/// C160-repeat-each-round: the space the new round reveals pays the owner
/// again, and the grain is available to that space's own action.
#[test]
fn c160_repeat_each_round_newest_space_pays_again() {
    let mut scenario = grain_utilization_game();
    let game = &mut scenario.game;
    play(game, 0, "C160");
    game.public.players[0].supply.grain = 0;
    open_round(game, RoundCard::VegetableSeeds);

    game.apply(Action {
        space: Space::VegetableSeeds,
        detail: Detail::None,
    })
    .expect("round 2's newest space pays before resolving");
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "the newest revealed space pays its owner"
    );
    assert_eq!(
        game.public.players[0].supply.vegetable, 1,
        "the space's own action still resolves"
    );
}

/// C160-owner-only: the card pays its owner only, never the player who happens
/// to be taking the action.
#[test]
fn c160_owner_only_pays_the_owner() {
    let mut scenario = grain_utilization_game();
    let game = &mut scenario.game;
    play(game, 1, "C160");
    open_round(game, RoundCard::VegetableSeeds);
    game.public.active_player = 1;

    game.apply(Action {
        space: Space::VegetableSeeds,
        detail: Detail::None,
    })
    .expect("seat 1 uses the newest space");
    assert_eq!(game.public.players[1].supply.grain, 1);
    assert_eq!(
        game.public.players[0].supply.grain, 0,
        "seat 0 does not own a copy"
    );
}

/// C160-basic-space-no-gain: a basic space that no round card opened never
/// pays, while the round-1 space does — even in round 1.
#[test]
fn c160_basic_space_no_gain() {
    let mut scenario = grain_utilization_game();
    let game = &mut scenario.game;
    prepare_sow_fixture(game);
    play(game, 0, "C160");
    // One vegetable keeps the space legal while grain stays at zero, so any
    // grain in the supply afterwards can only be C160's.
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.vegetable = 1;

    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .expect("Forest is available");
    assert_eq!(
        game.public.players[0].supply.grain, 0,
        "a basic space is never the newest round card's space"
    );

    // The engine passes the turn on after each placement; the second action in
    // this test belongs to seat 0 again.
    game.public.active_player = 0;
    game.apply(Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![Plant {
                cell: 11,
                crop: Crop::Vegetable,
                extra: false,
            }],
            bake: 0,
        },
    })
    .expect("the round-1 space pays its grain before its own action");
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "the newest round card's space pays its grain"
    );
    assert_eq!(
        game.public.players[0].supply.vegetable, 0,
        "the space's own sow still resolved"
    );
}

/// C160-four-player-only: the card is printed for four players only.
#[test]
fn c160_four_player_only() {
    assert!(card_set_for_game(4, true).definition("C160").is_some());
    assert!(card_set_for_game(3, true).definition("C160").is_none());
    assert!(card_set_for_game(2, true).definition("C160").is_none());
}

/// C160-published-shape: the pooled definition carries the printed cost (none),
/// printed points (zero) and destination, plus the 4-player guard and the gain.
#[test]
fn c160_published_shape_matches_the_printed_effect() {
    let set = card_set_for_game(4, true);
    let card = set.definition("C160").expect("C160 present at four seats");
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(
        card.effects.iter().any(|effect| matches!(
            effect,
            agricola_re_ai::cards::CardEffect::BeforeNewestSpaceGain {
                good: Good::Grain,
                amount: 1
            }
        )),
        "the grain gain must be published on the card: {:?}",
        card.effects
    );
}
