//! t_8614b22b: プレイ時制約・可変コスト・継続ペナルティ付き即時効果 (8枚).
//!
//! A020 畝立て鋤 / A054 信用貸し / B033 暖炉 / B036 ガラスビン / C032 張出便所 /
//! D037 彫像 / D050 対外援助 / E155 空想家.
//!
//! Covered per card: definition + registry reachability, dynamic play costs
//! (A020 round rows, B036 family scaling), play preconditions (C032
//! any-player card count, D037 unplayed rounds vs unused farm spaces), the
//! continuing restrictions (B033 no-renovation, D050 rounds 12-14 space ban,
//! E155 conditional family-growth ban with both release conditions), and
//! A054's non-harvest round-end payment / begging marker.

use agricola_re_ai::cards::{
    can_play, play, verified_basic_card_set, verified_play_constraint_cards, CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Game, House, Player, RoundCard, Space, Tile};
use agricola_re_ai::registry::build_default_registry;

fn base_set() -> CardSet {
    let mut set = verified_basic_card_set(2).expect("two-player base set");
    set.definitions.extend(verified_play_constraint_cards());
    set
}

/// A game whose card set carries the chapter, with `id` teleported into
/// player 0's hand and player 0 active in the current round.
fn game_with_in_hand(id: &str) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, base_set()).expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|x| x != id);
    }
    game.cards.undealt.retain(|x| x != id);
    game.cards.hands[0].push(id.to_owned());
    game.public.active_player = 0;
    game
}

/// A game with `id` already in player 0's played area (the on-play effects do
/// not fire; continuing restrictions and round-end dispatches do), with the
/// round's last worker reserved for player 0.
fn game_with_played(id: &str, food: u32) -> Game {
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, base_set()).expect("game setup");
    for hand in game.cards.hands.iter_mut() {
        hand.retain(|x| x != id);
    }
    game.cards.undealt.retain(|x| x != id);
    game.public.players[0].played_cards.push(id.to_owned());
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
    game.public.players[0].supply.food = food;
    game.public.players[1].supply.food = food;
    game
}

fn advance_to(game: &mut Game, round: u8) {
    while game.public.round < round {
        game.start_round().expect("round start succeeds");
    }
    game.public.active_player = 0;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] = game.public.work_quota[0] - 1;
}

/// Swap the round's just-revealed card with `card` from the hidden round
/// deck. The revealed count and the revealed+hidden multiset both stay
/// intact, so the engine's round-deck invariant keeps holding.
fn force_reveal(game: &mut Game, card: RoundCard) {
    if let Some(pos) = game.hidden_round_deck.iter().position(|c| *c == card) {
        let last = game.public.revealed.len() - 1;
        let moved_out = game.public.revealed[last];
        game.public.revealed[last] = card;
        game.hidden_round_deck[pos] = moved_out;
    } else {
        panic!("{card:?} is not in the hidden round deck");
    }
}

fn play_minor(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.to_owned(),
        },
    }
}

fn play_occupation(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
    }
}

// ---------------------------------------------------------------------------
// Registry reachability (all eight)
// ---------------------------------------------------------------------------

#[test]
fn all_eight_cards_are_reachable_through_the_default_registry() {
    let registry = build_default_registry().expect("default registry builds");
    for id in [
        "A020", "A054", "B033", "B036", "C032", "D037", "D050", "E155",
    ] {
        assert!(
            registry.get_by_external(id).is_some(),
            "{id} must be reachable through the default registry"
        );
        for players in [2usize, 3, 4] {
            assert!(
                agricola_re_ai::cards::card_set_for_game(players, true)
                    .definition(id)
                    .is_some(),
                "{id} must be dealable at {players} players (experimental pool)"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// A020 畝立て鋤
// ---------------------------------------------------------------------------

#[test]
fn a020_cost_is_one_grain_through_round_three() {
    let set = base_set();
    let card = set.definition("A020").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.grain = 1;
    assert!(can_play(&set, card, &p, 3, 0));
    // Round 4 without the extra food is not affordable.
    assert!(!can_play(&set, card, &p, 4, 0));
    p.supply.food = 1;
    assert!(can_play(&set, card, &p, 4, 0));
    assert!(can_play(&set, card, &p, 5, 0));
    // Round 6+: the text prices nothing after round 5, so the 1-grain base
    // cost applies.
    p.supply.food = 0;
    assert!(can_play(&set, card, &p, 6, 0));
}

#[test]
fn a020_pays_the_round_dependent_cost() {
    let set = base_set();
    let mut p = Player::new(0, 0);
    p.supply.grain = 1;
    let mut hand = vec!["A020".to_owned()];
    play(
        &set,
        &mut hand,
        &mut p,
        "A020",
        CardKind::MinorImprovement,
        3,
        0,
    )
    .expect("round 3 play");
    assert_eq!(p.supply.grain, 0, "round 3 pays 1 grain");
    assert_eq!(p.supply.food, 0, "round 3 pays no food");

    let mut p = Player::new(0, 0);
    p.supply.grain = 1;
    p.supply.food = 1;
    let mut hand = vec!["A020".to_owned()];
    play(
        &set,
        &mut hand,
        &mut p,
        "A020",
        CardKind::MinorImprovement,
        4,
        0,
    )
    .expect("round 4 play");
    assert_eq!(p.supply.grain, 0, "round 4 pays 1 grain");
    assert_eq!(p.supply.food, 0, "round 4 also pays 1 food");
}

#[test]
fn a020_plows_up_to_two_fields_on_play() {
    let mut game = game_with_in_hand("A020");
    advance_to(&mut game, 3);
    game.public.players[0].supply.grain = 1;
    game.apply(play_minor("A020")).expect("A020 plays");
    assert_eq!(game.public.players[0].fields(), 2, "up to 2 fields plowed");
}

#[test]
fn a020_plows_fewer_fields_when_the_farm_cannot_take_two() {
    let mut game = game_with_in_hand("A020");
    advance_to(&mut game, 3);
    game.public.players[0].supply.grain = 1;
    // Fourteen fields leave exactly one legal cell (cell 14, adjacent to 13).
    for cell in game.public.players[0].farm.iter_mut().take(14) {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    game.apply(play_minor("A020")).expect("A020 still plays");
    assert_eq!(
        game.public.players[0].fields(),
        15,
        "\"up to 2\" degrades to the number of legal cells"
    );
}

// ---------------------------------------------------------------------------
// A054 信用貸し
// ---------------------------------------------------------------------------

#[test]
fn a054_pays_one_food_at_each_non_harvest_round_end() {
    let mut game = game_with_played("A054", 10);
    let food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("action applies");
    // Day laborer +2, then the round-end payment -1.
    assert_eq!(game.public.players[0].supply.food, food + 2 - 1);
    assert_eq!(game.public.players[0].begging, 0);
}

#[test]
fn a054_takes_a_begging_marker_when_the_food_stock_is_short() {
    let mut game = game_with_played("A054", 0);
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("action applies");
    assert_eq!(
        game.public.players[0].begging, 1,
        "no food to pay: one begging marker"
    );
}

#[test]
fn a054_does_not_pay_at_a_harvest_round_end() {
    let mut game = game_with_played("A054", 10);
    advance_to(&mut game, 4);
    let food = game.public.players[0].supply.food;
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .expect("harvest round applies");
    // The harvest feeding takes 4 food (2 family members x 2 food) and day
    // laborer grants 2; the round-end payment must NOT fire on top.
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].supply.food, food - 4 + 2);
    assert_eq!(
        game.public.players[0].begging, 0,
        "harvest round: no payment"
    );
}

// ---------------------------------------------------------------------------
// B033 暖炉
// ---------------------------------------------------------------------------

fn clay_house_with_stone(game: &mut Game) {
    let p = &mut game.public.players[0];
    p.house = House::Clay;
    p.supply.stone = 3;
    // The starting rooms are cells 0 and 5; add a connected third room.
    p.farm[1].tile = Tile::Room;
}

#[test]
fn b033_requires_a_clay_or_stone_house() {
    let set = base_set();
    let card = set.definition("B033").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.stone = 1;
    assert!(!can_play(&set, card, &p, 3, 0), "wooden house cannot play");
    p.house = House::Clay;
    assert!(can_play(&set, card, &p, 3, 0));
    p.house = House::Stone;
    assert!(can_play(&set, card, &p, 3, 0));
}

#[test]
fn b033_grants_one_bonus_point_per_round_not_yet_started() {
    let mut game = game_with_in_hand("B033");
    advance_to(&mut game, 3);
    clay_house_with_stone(&mut game);
    game.apply(play_minor("B033")).expect("B033 plays");
    let p = &game.public.players[0];
    assert_eq!(p.bonus_points, 11, "rounds 4..=14 = 11 bonus points");
    assert_eq!(p.card_points, -3, "printed points stay in card_points");
}

#[test]
fn b033_blocks_renovation_after_play() {
    let mut game = game_with_in_hand("B033");
    advance_to(&mut game, 3);
    clay_house_with_stone(&mut game);
    force_reveal(&mut game, RoundCard::HouseRedevelopment);
    game.apply(play_minor("B033")).expect("B033 plays");
    assert_eq!(
        game.public.players[0]
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "B033")
            .count(),
        1
    );
    // The renovation would otherwise be legal (reed 1, clay rooms 3, stone 2
    // after the card's stone cost).
    game.public.players[0].supply.reed = 1;
    let err = game
        .apply(Action {
            space: Space::HouseRedevelopment,
            detail: Detail::Renovate {
                bonus_improvement: None,
                instant_bake: 0,
                pastures: vec![],
            },
        })
        .expect_err("B033 blocks renovation");
    assert!(err.contains("B033"), "unexpected error: {err}");
}

// ---------------------------------------------------------------------------
// B036 ガラスビン
// ---------------------------------------------------------------------------

#[test]
fn b036_cost_is_clay_and_food_per_family_member() {
    let set = base_set();
    let card = set.definition("B036").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.clay = 2;
    p.supply.food = 2;
    assert!(can_play(&set, card, &p, 3, 0), "family 2: 2 clay + 2 food");
    p.supply.clay = 1;
    assert!(!can_play(&set, card, &p, 3, 0));
    p.supply.clay = 2;
    p.supply.food = 1;
    assert!(!can_play(&set, card, &p, 3, 0));
    // Family 3 scales both goods.
    p.family = 3;
    p.supply.food = 2;
    assert!(!can_play(&set, card, &p, 3, 0));
    p.supply.clay = 3;
    p.supply.food = 3;
    assert!(can_play(&set, card, &p, 3, 0));
}

#[test]
fn b036_pays_the_scaled_cost_and_stays_in_played_area() {
    let mut game = game_with_in_hand("B036");
    advance_to(&mut game, 1);
    game.public.players[0].supply.clay = 2;
    game.public.players[0].supply.food = 2;
    game.apply(play_minor("B036")).expect("B036 plays");
    let p0 = &game.public.players[0];
    assert_eq!(p0.supply.clay, 0, "family 2 pays 2 clay");
    assert_eq!(p0.supply.food, 0, "family 2 pays 2 food");
    // Main spec (Issue #715): B036 is not a traveling card; it stays in the
    // owner's played area and is not passed to the left neighbour.
    assert!(
        p0.played_cards.iter().any(|id| id == "B036"),
        "the card stays in front of its owner"
    );
    assert!(
        !game.cards.hands[1].iter().any(|id| id == "B036"),
        "the card is not passed to the left neighbour's hand"
    );
}

// ---------------------------------------------------------------------------
// C032 張出便所
// ---------------------------------------------------------------------------

#[test]
fn c032_is_playable_while_every_player_has_at_most_four_cards() {
    let mut game = game_with_in_hand("C032");
    advance_to(&mut game, 1);
    game.public.players[0].supply.clay = 2;
    // Fillers move from the undealt pool to the played area (a legal
    // location transition; the location invariant rejects unknown or
    // double-located ids).
    let fillers: Vec<String> = game
        .cards
        .undealt
        .iter()
        .filter(|id| id.as_str() != "C032")
        .take(8)
        .cloned()
        .collect();
    game.cards.undealt.retain(|id| !fillers.contains(id));
    for id in &fillers[0..4] {
        game.public.players[0].played_cards.push(id.clone());
    }
    for id in &fillers[4..8] {
        game.public.players[1].played_cards.push(id.clone());
    }
    game.apply(play_minor("C032"))
        .expect("4 cards in front: playable");
}

#[test]
fn c032_is_blocked_when_any_player_has_five_cards_in_front() {
    let mut game = game_with_in_hand("C032");
    advance_to(&mut game, 1);
    game.public.players[0].supply.clay = 2;
    let fillers: Vec<String> = game
        .card_set
        .definitions
        .iter()
        .filter(|c| c.id != "C032")
        .map(|c| c.id.clone())
        .take(5)
        .collect();
    for id in &fillers {
        game.public.players[1].played_cards.push(id.clone());
    }
    let err = game.apply(play_minor("C032")).expect_err("blocked");
    assert!(err.contains("C032"), "unexpected error: {err}");
    // The observation-level helper agrees (policy parity).
    assert!(agricola_re_ai::cards::c032_play_blocked(
        &game.public.players
    ));
}

// ---------------------------------------------------------------------------
// D037 彫像
// ---------------------------------------------------------------------------

#[test]
fn d037_requires_more_unplayed_rounds_than_unused_farm_spaces() {
    let set = base_set();
    let card = set.definition("D037").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.stone = 1;
    // Round 3: 11 unplayed rounds vs 15 unused spaces -> not playable.
    assert!(!can_play(&set, card, &p, 3, 0));
    // Round 14 with a full farm: 0 unplayed vs 0 unused -> 0 > 0 is false.
    for cell in p.farm.iter_mut() {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
    }
    assert!(!can_play(&set, card, &p, 14, 0));
    // Round 13 with one unused space: 1 unplayed vs 1 unused -> not playable.
    p.farm[14].tile = Tile::Empty;
    assert!(!can_play(&set, card, &p, 13, 0));
    // Round 12 with one unused space: 2 unplayed > 1 unused -> playable.
    assert!(can_play(&set, card, &p, 12, 0));
    // Round 12 with two unused spaces: 2 > 2 is false.
    p.farm[13].tile = Tile::Empty;
    assert!(!can_play(&set, card, &p, 12, 0));
    // A stable occupies its space too.
    p.farm[13].tile = Tile::Empty;
    p.farm[13].stable = true;
    assert!(can_play(&set, card, &p, 12, 0));
}

// ---------------------------------------------------------------------------
// D050 対外援助
// ---------------------------------------------------------------------------

#[test]
fn d050_gains_six_food_then_bans_rounds_12_to_14() {
    let mut game = game_with_in_hand("D050");
    advance_to(&mut game, 1);
    let food = game.public.players[0].supply.food;
    game.apply(play_minor("D050")).expect("D050 plays");
    assert_eq!(game.public.players[0].supply.food, food + 6);

    advance_to(&mut game, 12);
    assert!(
        game.legal_spaces().is_empty(),
        "rounds 12-14: the owner has no usable spaces"
    );
    let err = game
        .apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect_err("the ban is engine-level");
    assert!(err.contains("D050"), "unexpected error: {err}");
}

#[test]
fn d050_ban_only_binds_the_owner() {
    let mut game = game_with_played("D050", 0);
    advance_to(&mut game, 12);
    game.public.active_player = 1;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[1] = game.public.work_quota[1] - 1;
    assert!(
        !game.legal_spaces().is_empty(),
        "the other player is unaffected"
    );
}

// ---------------------------------------------------------------------------
// E155 空想家
// ---------------------------------------------------------------------------

#[test]
fn e155_gains_stone_vegetable_and_boars_in_rounds_1_to_4() {
    let mut game = game_with_in_hand("E155");
    advance_to(&mut game, 4);
    // Round 4 is a harvest round: stock enough food so the feeding phase
    // cannot consume the gained vegetable.
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game.apply(play_occupation("E155")).expect("E155 plays");
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 1, "round 4: 1 stone");
    assert_eq!(p.supply.vegetable, 1, "round 4: 1 vegetable");
    assert_eq!(
        p.animal_count(agricola_re_ai::model::Animal::Boar),
        1,
        "2 boars with no pasture: the pet slot keeps 1, the overflow is lost"
    );
}

#[test]
fn e155_gains_nothing_from_round_5() {
    let mut game = game_with_in_hand("E155");
    advance_to(&mut game, 5);
    game.apply(play_occupation("E155")).expect("E155 plays");
    let p = &game.public.players[0];
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.supply.vegetable, 0);
    assert_eq!(p.animal_count(agricola_re_ai::model::Animal::Boar), 0);
}

fn game_with_e155_passive() -> Game {
    let mut game = game_with_played("E155", 10);
    force_reveal(&mut game, RoundCard::FamilyGrowthWithRoom);
    // A third room (cell 1, adjacent to starting room 0) so the with-room
    // growth is legal once the ban is lifted.
    game.public.players[0].farm[1].tile = Tile::Room;
    game
}

#[test]
fn e155_blocks_family_growth_until_round_11_unless_others_grew() {
    let mut game = game_with_e155_passive();
    advance_to(&mut game, 5);
    let err = game
        .apply(Action {
            space: Space::FamilyGrowthWithRoom,
            detail: Detail::None,
        })
        .expect_err("the ban holds through round 11");
    assert!(err.contains("E155"), "unexpected error: {err}");
    // Escape clause: every OTHER player has grown past the starting 2.
    game.public.players[1].family = 3;
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .expect("the ban lifts once every other player has grown");
    assert_eq!(game.public.players[0].family, 3);
}

#[test]
fn e155_ban_ends_at_round_12() {
    let mut game = game_with_e155_passive();
    advance_to(&mut game, 12);
    game.apply(Action {
        space: Space::FamilyGrowthWithRoom,
        detail: Detail::None,
    })
    .expect("round 12: the printed ban is over");
    assert_eq!(game.public.players[0].family, 3);
}
