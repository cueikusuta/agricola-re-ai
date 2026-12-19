use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::{FeedSource, FeedingPlan, HarvestDetailPolicy};
use agricola_re_ai::model::{Observation, Space};
use agricola_re_ai::{Config, Game, House};
use Space::*;

/// Custom harvest policy for E048 tests that ensures no explicit feeding choices
/// are made, allowing automatic effects to resolve cleanly.
struct E048HarvestPolicy;

impl HarvestDetailPolicy for E048HarvestPolicy {
    fn plan_feeding(&self, obs: &Observation) -> FeedingPlan {
        let mut plan = FeedingPlan::default();
        // No explicit feeding choices - let automatic effects resolve first
        plan
    }
}

fn take(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

/// Helper to set up a game state with E048 played and a specific house type.
/// Returns the game in a state just before a harvest feeding phase.
fn setup_game_with_e048_and_house(house: House) -> Game {
    let set = card_set_for_game(2, true);

    // Get available cards, ensuring we can play E048
    let minors: Vec<_> = set
        .definitions
        .iter()
        .filter(|c| c.kind == agricola_re_ai::cards::CardKind::MinorImprovement && c.id != "E048")
        .map(|c| c.id.clone())
        .collect();

    let occupations: Vec<_> = set
        .definitions
        .iter()
        .filter(|c| c.kind == agricola_re_ai::cards::CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();

    // Build hands: player 0 gets E048, others get fillers
    let mut hands = vec![vec!["E048".to_owned()], vec![]];

    // Add fillers to hands
    let mut minor_iter = minors.iter();
    let mut occ_iter = occupations.iter();

    for seat in 0..2 {
        while hands[seat].len() < 7 {
            if let Some(card) = minor_iter.next() {
                hands[seat].push(card.clone());
            } else if let Some(card) = occ_iter.next() {
                hands[seat].push(card.clone());
            } else {
                break;
            }
        }
    }

    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            seed: 12345,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap();

    // Play E048 at Meeting Place
    game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "E048".into(),
        },
    })
    .unwrap();

    // Build the house the player needs for the test
    // For clay house: need to build at Grove (B158) with 1 clay
    // For stone house: need to build at Grove (B158) with 1 stone
    // For wood house: no action needed

    let clay_cost = game.public.players[0].supply.clay;

    match house {
        House::Clay => {
            // Build clay house at Grove
            game.apply(Action {
                space: Grove,
                detail: Detail::BuildFromStore {
                    house: Some(House::Clay),
                },
            })
            .unwrap();
        }
        House::Stone => {
            // Build stone house at Grove (requires clay first, then stone)
            if clay_cost == 0 {
                // Need to get clay first
                game.apply(Action {
                    space: ClayPit,
                    detail: Detail::None,
                })
                .unwrap();
            }
            game.apply(Action {
                space: Grove,
                detail: Detail::BuildFromStore {
                    house: Some(House::Stone),
                },
            })
            .unwrap();
        }
        House::Wood => {
            // Wood house is default, no action needed
        }
    }

    game
}

/// Test E048-clay: A player with E048 and a clay house should gain 1 food
/// during each harvest feeding phase.
#[test]
fn e048_clay_house_gains_one_food_per_harvest_feeding() {
    let mut game = setup_game_with_e048_and_house(House::Clay);

    // Verify E048 is played and clay house is built
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "E048"));
    assert_eq!(game.public.players[0].house, House::Clay);

    // Record initial food
    let initial_food = game.public.players[0].supply.food;

    // Run harvest feeding phase
    game.apply_with_harvest_policy(take(ReedBank), &E048HarvestPolicy)
        .unwrap();

    let p0 = &game.public.players[0];

    // Verify E048 is still played
    assert!(p0.played_cards.iter().any(|c| c == "E048"));

    // The key assertion: with clay house, player should have gained food
    // during feeding phase
    assert!(
        p0.supply.food >= initial_food + 1,
        "Clay house should grant at least 1 food during harvest feeding"
    );
}

/// Test E048-stone: A player with E048 and a stone house should gain 2 food
/// during each harvest feeding phase.
#[test]
fn e048_stone_house_gains_two_food_per_harvest_feeding() {
    let mut game = setup_game_with_e048_and_house(House::Stone);

    // Verify E048 is played and stone house is built
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "E048"));
    assert_eq!(game.public.players[0].house, House::Stone);

    // Record initial food
    let initial_food = game.public.players[0].supply.food;

    // Run harvest feeding phase
    game.apply_with_harvest_policy(take(ReedBank), &E048HarvestPolicy)
        .unwrap();

    let p0 = &game.public.players[0];

    // Verify E048 is still played
    assert!(p0.played_cards.iter().any(|c| c == "E048"));

    // With stone house, player should have gained 2 food during feeding phase
    assert!(
        p0.supply.food >= initial_food + 2,
        "Stone house should grant at least 2 food during harvest feeding"
    );
}

/// Test E048-wood: A player with E048 and a wood house should gain 0 food
/// during each harvest feeding phase (no automatic food gain).
#[test]
fn e048_wood_house_gains_no_food_per_harvest_feeding() {
    let mut game = setup_game_with_e048_and_house(House::Wood);

    // Verify E048 is played and wood house (default)
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|c| c == "E048"));
    assert_eq!(game.public.players[0].house, House::Wood);

    // Record initial food
    let initial_food = game.public.players[0].supply.food;

    // Run harvest feeding phase
    game.apply_with_harvest_policy(take(ReedBank), &E048HarvestPolicy)
        .unwrap();

    let p0 = &game.public.players[0];

    // Verify E048 is still played
    assert!(p0.played_cards.iter().any(|c| c == "E048"));

    // With wood house, player should NOT have gained food from E048
    // (food may come from other sources, but E048 should not add any)
    // We verify this by checking food hasn't increased from E048 effect
    // Note: There might be other food sources, so we just check E048 doesn't add
    assert_eq!(
        p0.supply.food, initial_food,
        "Wood house should grant 0 food from E048 during harvest feeding"
    );
}
