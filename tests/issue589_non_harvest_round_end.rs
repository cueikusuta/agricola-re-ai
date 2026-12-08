//! Issue #589: the non-harvest round-end trigger family (5 cards).
//!
//! A084 穀物飼料 (Silage), B053 彫刻学科 (Sculpture Course), C084 ライ麦飼料
//! (Perennial Rye), D064 焼き菓子教室 (Baking Course), D167 純血種の育成者
//! (Pure Breeder). Every card of the family triggers at the end of a round
//! WITHOUT a harvest (rounds 1/2/3/5/6/8/10/12; HARVEST_ROUNDS are
//! 4/7/9/11/13/14) through the `EventKind::RoundEnd` dispatch, and the
//! special-breeding trio shares `breeding::special_breed_one`, which mirrors
//! the normal breeding conditions (at least 2 animals of the species plus
//! room for one more newborn) but is NOT a breeding phase: no breeding-phase
//! trigger fires from it.
//!
//! Specs: data/bga-card-specs/{A084,B053,C084,D064,D167}.json (checked
//! 2026-12-08); test contracts: data/bga-card-tests/<id>.json.
//!
//! The round-end dispatcher cannot represent player decisions, so every
//! printed "may" of the family resolves greedily (fire when able), the same
//! convention as the other round-boundary effects in the engine; the tests
//! below pin that resolution (B053 prefers the wood exchange listed first,
//! A084 pays from the supply first and only then from standing field grain,
//! C084 never touches field grain, D064 uses the card's own 1 grain -> 2 food
//! rate regardless of the owner's baking improvements).

use agricola_re_ai::cards::{
    apply_on_play_effects, can_play, card_set_for_game, verified_band_a_cards,
    verified_band_b_cards, verified_band_c_cards, verified_band_d_cards, verified_basic_card_set,
    CardDefinition, CardEffect, CardKind, CardRequirement, CardSet, PostPlayDestination,
    RoundEndExchangeOption,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Animal, Config, Crop, Game, Good, Player, RoundCard, Space, Tile};
use agricola_re_ai::registry::build_default_registry;

// ========================================================================
// Fixtures
// ========================================================================

fn band_definition(id: &str) -> CardDefinition {
    let bands = [
        verified_band_a_cards(),
        verified_band_b_cards(),
        verified_band_c_cards(),
        verified_band_d_cards(),
    ];
    for definition in bands.into_iter().flatten() {
        if definition.id == id {
            return definition;
        }
    }
    panic!("{id} must be defined in the verified bands");
}

fn set_with(players: usize, ids: &[&str]) -> CardSet {
    // verified_basic_card_set supports two players only; bigger games use
    // the regular per-count pool.
    let mut set = if players == 2 {
        verified_basic_card_set(2).expect("basic card set builds")
    } else {
        card_set_for_game(players, true)
    };
    for id in ids {
        if set.definition(id).is_none() {
            set.definitions.push(band_definition(id));
        }
    }
    set
}

fn game_with(players: usize, ids: &[&str]) -> Game {
    let config = Config {
        players,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set_with(players, ids)).expect("game builds");
    while game.public.round < 1 {
        game.start_round().expect("round starts");
    }
    game
}

/// Put the cards into `pid`'s played area without going through a play action
/// (the established round-end effect fixture; the on-play path is exercised
/// separately through `apply_on_play_effects`).
fn teleport_into_play(game: &mut Game, pid: usize, ids: &[&str]) {
    for id in ids {
        for hand in game.cards.hands.iter_mut() {
            hand.retain(|h| h != id);
        }
        game.cards.undealt.retain(|h| h != id);
        game.public.players[pid].played_cards.push(id.to_string());
    }
}

/// Reveal the Fencing round card so the Fencing space is available (the
/// farm_animals.rs fixture pattern).
fn reveal_fencing(game: &mut Game) {
    if game.public.revealed.contains(&RoundCard::Fencing) {
        return;
    }
    let at = game
        .hidden_round_deck
        .iter()
        .position(|&x| x == RoundCard::Fencing)
        .expect("Fencing is in the round deck");
    let old = game.public.revealed[0];
    game.public.revealed[0] = RoundCard::Fencing;
    game.hidden_round_deck[at] = old;
}

/// A one-cell pasture holding `quantity` animals of one species, built
/// through the real Fencing action so fences and pasture boundaries agree
/// (direct `pastures` pushes fail `validate_player_state`). The active
/// player is restored afterwards; the spent Fencing worker is irrelevant
/// because `complete_round*` rewrites the placement ledger.
fn give_pasture(game: &mut Game, pid: usize, cell: usize, animal: Animal, quantity: u32) {
    reveal_fencing(game);
    {
        let player = &mut game.public.players[pid];
        player.supply.wood = 15;
        player.farm[cell].stable = false;
        player.farm[cell].tile = Tile::Empty;
    }
    let saved_active = game.public.active_player;
    game.public.active_player = pid;
    game.apply(Action {
        space: Space::Fencing,
        detail: Detail::Fence {
            pastures: vec![vec![cell]],
        },
    })
    .expect("fence built");
    game.public.active_player = saved_active;
    let pasture = game.public.players[pid].pastures.last_mut().unwrap();
    assert_eq!(pasture.cells, vec![cell]);
    pasture.animal = Some(animal);
    pasture.quantity = quantity;
}

/// A growing grain field holding `amount` grain about to stay standing
/// (non-harvest rounds never harvest it).
fn give_field_grain(game: &mut Game, pid: usize, cell: usize, amount: u8) {
    game.public.players[pid].farm[cell].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: amount,
    };
}

/// Place every worker except `pid`'s last one, then take one DayLaborer
/// placement as `pid`: with the quota full the engine resolves the round
/// (round-end dispatch for non-harvest rounds) and starts the next round.
fn complete_round_for(game: &mut Game, pid: usize) {
    game.public.active_player = pid;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[pid] -= 1;
    let action = Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    };
    game.apply(action).expect("round completes");
}

/// Same as `complete_round_for` for a harvest round: the placement commits
/// the whole harvest (field phase + feeding + breeding) through the policy,
/// then the round-end dispatch fires (gated off for the family) and the next
/// round starts.
fn complete_harvest_round_for(game: &mut Game, pid: usize) {
    game.public.active_player = pid;
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[pid] -= 1;
    let action = Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    };
    game.apply_with_harvest_policy(action, &SimpleHarvestDetails)
        .expect("harvest round completes");
}

fn sheep_count(game: &Game, pid: usize) -> u32 {
    game.public.players[pid].animal_count(Animal::Sheep)
}

fn boar_count(game: &Game, pid: usize) -> u32 {
    game.public.players[pid].animal_count(Animal::Boar)
}

fn cattle_count(game: &Game, pid: usize) -> u32 {
    game.public.players[pid].animal_count(Animal::Cattle)
}

fn field_grain(game: &Game, pid: usize, cell: usize) -> u8 {
    match game.public.players[pid].farm[cell].tile {
        Tile::Field { crop, remaining } => {
            if crop == Some(Crop::Grain) {
                remaining
            } else {
                assert!(crop.is_none(), "cell {cell} is not a grain field");
                0
            }
        }
        _ => panic!("cell {cell} is not a field"),
    }
}

// ========================================================================
// Definition / registry parity (all 5 cards)
// ========================================================================

/// One printed card: (id, kind, cost, effects).
type PrintedCard<'a> = (&'a str, CardKind, &'a [(Good, u32)], &'a [CardEffect]);

#[test]
fn family_definitions_match_the_printed_cards_and_the_registry() {
    let expected: [PrintedCard; 5] = [
        (
            "A084",
            CardKind::MinorImprovement,
            &[],
            &[
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumFieldCount(2),
                },
                CardEffect::SpecialBreed {
                    grain: 1,
                    allow_field_grain: true,
                },
            ],
        ),
        (
            "B053",
            CardKind::MinorImprovement,
            &[(Good::Grain, 1)],
            &[CardEffect::RoundEndOptionalExchange {
                options: vec![
                    RoundEndExchangeOption {
                        give_supply: vec![(Good::Wood, 1)],
                        receive_food: 2,
                    },
                    RoundEndExchangeOption {
                        give_supply: vec![(Good::Stone, 1)],
                        receive_food: 4,
                    },
                ],
            }],
        ),
        (
            "C084",
            CardKind::MinorImprovement,
            &[(Good::Food, 1)],
            &[
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(2),
                },
                CardEffect::SpecialBreed {
                    grain: 1,
                    allow_field_grain: false,
                },
            ],
        ),
        (
            "D064",
            CardKind::MinorImprovement,
            &[],
            &[
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumOccupations(1),
                },
                CardEffect::RoundEndBakeBread { grain: 1, food: 2 },
            ],
        ),
        (
            "D167",
            CardKind::Occupation,
            &[],
            &[
                CardEffect::Prerequisite {
                    rule: CardRequirement::MinimumPlayers(4),
                },
                CardEffect::OnPlayGain {
                    good: Good::Wood,
                    amount: 1,
                },
                CardEffect::SpecialBreed {
                    grain: 0,
                    allow_field_grain: false,
                },
            ],
        ),
    ];
    let registry = build_default_registry().expect("default registry builds");
    for (id, kind, cost, effects) in expected {
        let card = band_definition(id);
        assert_eq!(card.kind, kind, "{id} kind");
        assert_eq!(card.cost, cost.to_vec(), "{id} cost");
        assert_eq!(card.points, 0, "{id} points");
        assert_eq!(card.effects.as_slice(), effects, "{id} effects");
        // The whole family stays in the played area: the effect is recurring
        // per round (D064's spec post_play was corrected from
        // left_neighbor_hand for exactly this reason).
        assert_eq!(
            card.post_play,
            PostPlayDestination::PlayedArea,
            "{id} post_play"
        );
        let registered = registry
            .get_by_external(id)
            .unwrap_or_else(|| panic!("{id} must be reachable through the registry"));
        assert_eq!(
            registered.to_card_definition(),
            card,
            "{id} registry parity"
        );
    }
}

// ========================================================================
// A084 穀物飼料 (Silage)
// ========================================================================

#[test]
fn a084_breeds_one_animal_for_one_supply_grain_at_round_end() {
    let mut game = game_with(2, &["A084"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["A084"]);
    give_pasture(&mut game, pid, 12, Animal::Sheep, 2);
    game.public.players[pid].supply.grain = 1;

    complete_round_for(&mut game, pid);

    assert_eq!(game.public.round, 2, "round 1 (no harvest) advances");
    assert_eq!(sheep_count(&game, pid), 3, "exactly one sheep is born");
    assert_eq!(game.public.players[pid].supply.grain, 0, "1 grain paid");
    game.validate().expect("state stays valid");
}

#[test]
fn a084_pays_standing_field_grain_when_the_supply_is_empty() {
    let mut game = game_with(2, &["A084"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["A084"]);
    give_pasture(&mut game, pid, 12, Animal::Cattle, 2);
    give_field_grain(&mut game, pid, 11, 1);
    assert_eq!(game.public.players[pid].supply.grain, 0);

    complete_round_for(&mut game, pid);

    assert_eq!(cattle_count(&game, pid), 3, "one calf is born");
    assert_eq!(
        field_grain(&game, pid, 11),
        0,
        "the standing grain was paid"
    );
    assert_eq!(game.public.players[pid].supply.grain, 0);
    game.validate().expect("state stays valid");
}

#[test]
fn a084_pays_nothing_without_an_eligible_species() {
    let mut game = game_with(2, &["A084"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["A084"]);
    give_pasture(&mut game, pid, 12, Animal::Sheep, 1);
    game.public.players[pid].supply.grain = 1;

    complete_round_for(&mut game, pid);

    assert_eq!(sheep_count(&game, pid), 1, "one animal cannot breed");
    assert_eq!(game.public.players[pid].supply.grain, 1, "nothing is paid");
    game.validate().expect("state stays valid");
}

#[test]
fn a084_does_not_fire_in_a_harvest_round() {
    let mut game = game_with(2, &["A084"]);
    let pid = game.public.active_player;
    while game.public.round < 4 {
        game.start_round().expect("round starts");
    }
    teleport_into_play(&mut game, pid, &["A084"]);
    give_pasture(&mut game, pid, 12, Animal::Sheep, 2);
    game.public.players[pid].supply.grain = 1;

    complete_harvest_round_for(&mut game, pid);

    // The harvest-phase breeding (BreedingPlan::simple) still births one
    // sheep into the pasture with free capacity — but A084 must add nothing
    // on top of it and must not touch the grain.
    assert_eq!(
        sheep_count(&game, pid),
        3,
        "only the harvest breeding fired"
    );
    assert_eq!(
        game.public.players[pid].supply.grain, 1,
        "A084 paid nothing"
    );
    game.validate().expect("state stays valid");
}

#[test]
fn a084_requires_two_field_tiles_to_play() {
    let set = set_with(2, &["A084"]);
    let card = set.definition("A084").expect("A084 in set").clone();
    let mut player = Player::new(0, 0);
    assert!(
        !can_play(&set, &card, &player, 0),
        "no fields: not playable"
    );
    player.farm[11].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(!can_play(&set, &card, &player, 0), "1 field: not playable");
    player.farm[12].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    assert!(can_play(&set, &card, &player, 0), "2 fields: playable");
}

// ========================================================================
// C084 ライ麦飼料 (Perennial Rye)
// ========================================================================

#[test]
fn c084_breeds_for_one_supply_grain_only() {
    let mut game = game_with(2, &["C084"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["C084"]);
    give_pasture(&mut game, pid, 12, Animal::Boar, 2);
    give_field_grain(&mut game, pid, 11, 1);
    game.public.players[pid].supply.grain = 1;

    complete_round_for(&mut game, pid);

    assert_eq!(boar_count(&game, pid), 3, "exactly one boar is born");
    assert_eq!(
        game.public.players[pid].supply.grain, 0,
        "supply grain paid"
    );
    assert_eq!(
        field_grain(&game, pid, 11),
        1,
        "unlike A084, standing field grain is NOT usable"
    );
    game.validate().expect("state stays valid");
}

#[test]
fn c084_cannot_pay_with_field_grain() {
    let mut game = game_with(2, &["C084"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["C084"]);
    give_pasture(&mut game, pid, 12, Animal::Boar, 2);
    give_field_grain(&mut game, pid, 11, 1);
    assert_eq!(game.public.players[pid].supply.grain, 0);

    complete_round_for(&mut game, pid);

    assert_eq!(
        boar_count(&game, pid),
        2,
        "nothing breeds without supply grain"
    );
    assert_eq!(field_grain(&game, pid, 11), 1, "field grain untouched");
    game.validate().expect("state stays valid");
}

// ========================================================================
// B053 彫刻学科 (Sculpture Course)
// ========================================================================

#[test]
fn b053_exchanges_wood_for_two_food_first() {
    let mut game = game_with(2, &["B053"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["B053"]);
    game.public.players[pid].supply.wood = 1;
    game.public.players[pid].supply.stone = 1;
    let food = game.public.players[pid].supply.food;

    complete_round_for(&mut game, pid);

    let p = &game.public.players[pid];
    assert_eq!(p.supply.wood, 0, "the wood option (listed first) fired");
    assert_eq!(p.supply.stone, 1, "only ONE exchange per round");
    assert_eq!(p.supply.food, food + 2 + 2, "exchange + DayLaborer");
    game.validate().expect("state stays valid");
}

#[test]
fn b053_exchanges_stone_for_four_food_without_wood() {
    let mut game = game_with(2, &["B053"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["B053"]);
    game.public.players[pid].supply.stone = 1;
    let food = game.public.players[pid].supply.food;

    complete_round_for(&mut game, pid);

    let p = &game.public.players[pid];
    assert_eq!(p.supply.stone, 0);
    assert_eq!(p.supply.food, food + 4 + 2, "exchange + DayLaborer");
    game.validate().expect("state stays valid");
}

#[test]
fn b053_exchanges_nothing_without_resources() {
    let mut game = game_with(2, &["B053"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["B053"]);
    let food = game.public.players[pid].supply.food;

    complete_round_for(&mut game, pid);

    assert_eq!(
        game.public.players[pid].supply.food,
        food + 2,
        "only the DayLaborer food arrived"
    );
    game.validate().expect("state stays valid");
}

// ========================================================================
// D064 焼き菓子教室 (Baking Course)
// ========================================================================

#[test]
fn d064_bakes_one_grain_into_two_food_at_round_end() {
    let mut game = game_with(2, &["D064"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["D064"]);
    game.public.players[pid].supply.grain = 1;
    let food = game.public.players[pid].supply.food;

    complete_round_for(&mut game, pid);

    let p = &game.public.players[pid];
    assert_eq!(p.supply.grain, 0, "1 grain baked");
    assert_eq!(p.supply.food, food + 2 + 2, "bake + DayLaborer");
    game.validate().expect("state stays valid");
}

#[test]
fn d064_bakes_nothing_without_grain() {
    let mut game = game_with(2, &["D064"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["D064"]);
    let food = game.public.players[pid].supply.food;

    complete_round_for(&mut game, pid);

    let p = &game.public.players[pid];
    assert_eq!(p.supply.grain, 0);
    assert_eq!(p.supply.food, food + 2, "only the DayLaborer food");
    game.validate().expect("state stays valid");
}

#[test]
fn d064_does_not_bake_in_a_harvest_round() {
    let mut game = game_with(2, &["D064"]);
    let pid = game.public.active_player;
    while game.public.round < 4 {
        game.start_round().expect("round starts");
    }
    teleport_into_play(&mut game, pid, &["D064"]);
    game.public.players[pid].supply.grain = 1;
    game.public.players[pid].supply.food = 10;

    complete_harvest_round_for(&mut game, pid);

    let p = &game.public.players[pid];
    assert_eq!(p.supply.grain, 1, "the harvest round does not bake");
    assert_eq!(
        p.supply.food,
        10 + 2 - 4,
        "DayLaborer food minus feeding for two people"
    );
    game.validate().expect("state stays valid");
}

#[test]
fn d064_requires_one_occupation_and_is_free() {
    // Filler occupation so the MinimumOccupations(1) prerequisite has
    // something to count (the same pattern ch02 uses).
    let mut set = verified_basic_card_set(2).expect("basic card set builds");
    set.definitions.push(band_definition("D064"));
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "OCC_FILLER".to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });
    let card = set.definition("D064").expect("D064 in set").clone();
    let mut player = Player::new(0, 0);
    assert!(
        !can_play(&set, &card, &player, 0),
        "no occupation: not playable"
    );
    player.played_cards.push("OCC_FILLER".to_owned());
    assert!(can_play(&set, &card, &player, 0), "1 occupation: playable");
}

// ========================================================================
// D167 純血種の育成者 (Pure Breeder)
// ========================================================================

#[test]
fn d167_gains_wood_on_play_and_breeds_free_at_round_end() {
    let mut game = game_with(4, &["D167"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["D167"]);
    give_pasture(&mut game, pid, 12, Animal::Sheep, 2);
    game.public.players[pid].supply.grain = 5;
    let wood = game.public.players[pid].supply.wood;

    // On-play effect: gain 1 wood (effect-only path, like ch02).
    let set = set_with(4, &["D167"]);
    apply_on_play_effects(&set, &mut game.public.players[pid], "D167")
        .expect("on-play gain applies");
    assert_eq!(game.public.players[pid].supply.wood, wood + 1);

    complete_round_for(&mut game, pid);

    let p = &game.public.players[pid];
    assert_eq!(sheep_count(&game, pid), 3, "exactly one sheep is born");
    assert_eq!(p.supply.grain, 5, "D167 never pays grain");
    game.validate().expect("state stays valid");
}

#[test]
fn d167_breeds_nothing_without_an_eligible_species() {
    let mut game = game_with(4, &["D167"]);
    let pid = game.public.active_player;
    teleport_into_play(&mut game, pid, &["D167"]);
    give_pasture(&mut game, pid, 12, Animal::Sheep, 1);

    complete_round_for(&mut game, pid);

    assert_eq!(sheep_count(&game, pid), 1, "one animal cannot breed");
    game.validate().expect("state stays valid");
}

#[test]
fn d167_does_not_fire_in_a_harvest_round() {
    let mut game = game_with(4, &["D167"]);
    let pid = game.public.active_player;
    while game.public.round < 4 {
        game.start_round().expect("round starts");
    }
    teleport_into_play(&mut game, pid, &["D167"]);
    give_pasture(&mut game, pid, 12, Animal::Sheep, 2);

    complete_harvest_round_for(&mut game, pid);

    // Only the harvest-phase breeding fires (2 -> 3); D167 must add nothing.
    assert_eq!(sheep_count(&game, pid), 3);
    game.validate().expect("state stays valid");
}

/// D167 is 4-player only: a 2-player set containing it is refused at game
/// entry (the MinimumPlayers(4) guard; the B153 precedent).
#[test]
fn d167_is_refused_in_a_two_player_game() {
    let config = Config {
        players: 2,
        seed: 11,
        additional_action_space_enabled: false,
    };
    assert!(
        Game::with_cards(config, set_with(2, &["D167"])).is_err(),
        "D167 is not eligible at 2 players"
    );
}
