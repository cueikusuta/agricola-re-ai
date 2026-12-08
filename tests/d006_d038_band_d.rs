//! Scenario tests for D006 珪化木 (Petrified Wood) and D038 搾乳台 (Milking Stool).
//!
//! Contracts:
//! - D006 (`data/bga-card-specs/D006.json`, ledger prerequisite `職業2`, pass-left):
//!   Cost 0, printed points 0, prerequisite 2 occupations. On play, immediately
//!   exchange up to 3 wood for 1 stone each, then pass to the left neighbour's hand.
//!   Note: `card_events::handle_on_play_exchange` resolves deterministically up to
//!   `min(available_wood, 3)` (same engine convention as A036 because `dispatch_play`
//!   does not pause for an intermediate numeric choice).
//! - D038 (`data/bga-card-specs/D038.json`, ledger prerequisite `職業2`):
//!   Cost 1 wood, printed points 0, prerequisite 2 occupations. During each harvest's
//!   field phase, gain 1/2/3 food when owning at least 1/3/5 cattle. At end-game
//!   scoring, gain 1 bonus point per 2 cattle.

use agricola_re_ai::cards::{
    can_play, end_game_bonus, verified_band_d_cards, verified_basic_card_set, CardEffect, CardKind,
    CardRequirement, CardSet, ExchangeResource, HarvestFieldRule, ScoreBonusRule,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::harvest::SimpleHarvestDetails;
use agricola_re_ai::model::{Animal, Config, Game, Good, Pasture, Player, Space, Tile};
use agricola_re_ai::score::score_with_cards;
use std::collections::BTreeSet;

fn band_d_set() -> CardSet {
    CardSet {
        definitions: verified_band_d_cards(),
    }
}

fn game_with_band_d() -> Game {
    let mut set = verified_basic_card_set(2).expect("2p base set");
    set.definitions
        .extend(verified_band_d_cards().into_iter().filter(|card| {
            CardSet {
                definitions: vec![card.clone()],
            }
            .projected_for_players(2)
            .is_ok()
        }));
    let config = Config {
        players: 2,
        seed: 19,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("game with band D cards");
    game.start_round().unwrap();
    game
}

/// Round-4 harvest fixture (same pattern as `tests/d063_lynchet.rs`): one
/// worker short of the quota so a single DayLaborer placement (+2 food, then
/// harvest field phase, then feeding -4 food for 2 family members) runs the
/// full production harvest through the public API.
fn round4_harvest_fixture(pastures: Vec<Vec<usize>>) -> Game {
    let mut set = verified_basic_card_set(2).expect("2p base set");
    set.definitions
        .extend(verified_band_d_cards().into_iter().filter(|card| {
            CardSet {
                definitions: vec![card.clone()],
            }
            .projected_for_players(2)
            .is_ok()
        }));
    let config = Config {
        players: 2,
        seed: 19,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards(config, set).expect("game with band D cards");
    while game.public.round < 4 {
        game.start_round().unwrap();
    }
    if !pastures.is_empty() {
        game.public.active_player = 0;
        game.public.players[0].supply.wood = 15;
        game.apply(Action {
            space: Space::Fencing,
            detail: Detail::Fence { pastures },
        })
        .expect("build valid fenced pastures for harvest fixture");
    }
    game.public.used = BTreeSet::from([Space::Farmland]);
    game.public.workers_placed = game.public.work_quota.clone();
    game.public.workers_placed[0] -= 1;
    game.public.active_player = 0;
    game.public.players[0].supply.food = 10;
    game.public.players[1].supply.food = 10;
    game
}

fn put_in_hand(game: &mut Game, player_idx: usize, id: &str) {
    for hand in &mut game.cards.hands {
        hand.retain(|c| c != id);
    }
    game.cards.undealt.retain(|c| c != id);
    game.cards.hands[player_idx].push(id.to_string());
}

fn teleport_into_play(game: &mut Game, player_idx: usize, ids: &[&str]) {
    for id in ids {
        for hand in &mut game.cards.hands {
            hand.retain(|c| c != id);
        }
        game.cards.undealt.retain(|c| c != id);
        game.public.players[player_idx]
            .played_cards
            .push((*id).to_string());
    }
}

fn add_animals_in_pasture(
    player: &mut Player,
    id: u8,
    cells: Vec<usize>,
    animal: Animal,
    qty: u32,
) {
    for &c in &cells {
        player.farm[c].tile = Tile::Pasture { id };
    }
    player.pastures.push(Pasture {
        id,
        cells,
        animal: Some(animal),
        quantity: qty,
    });
}

// =========================================================================
// D006 珪化木 (Petrified Wood)
// =========================================================================

#[test]
fn d006_definition_and_preset_exclusion() {
    let set = band_d_set();
    let card = set.definition("D006").expect("D006 registered in band_d");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::MinimumOccupations(2),
    }));
    assert!(card.effects.contains(&CardEffect::OnPlayExchange {
        give: vec![ExchangeResource::Good(Good::Wood)],
        receive: vec![ExchangeResource::Good(Good::Stone)],
        give_is_cost: false,
        optional: true,
        cap: Some(3),
    }));
    assert!(card.effects.contains(&CardEffect::PostPlayPassLeft));

    let preset = verified_basic_card_set(2).unwrap();
    assert!(
        preset.definition("D006").is_none(),
        "D006 must stay out of the 2-player A/B preset"
    );
}

#[test]
fn d006_requires_two_occupations() {
    let set = band_d_set();
    let card = set.definition("D006").unwrap();
    let mut p = Player::new(0, 0);
    assert!(
        !can_play(&set, card, &p, 0),
        "0 occupations cannot play D006"
    );
    p.played_cards.push("D100".into());
    assert!(
        !can_play(&set, card, &p, 0),
        "1 occupation cannot play D006"
    );
    p.played_cards.push("D105".into());
    assert!(can_play(&set, card, &p, 0), "2 occupations can play D006");
}

#[test]
fn d006_play_exchanges_wood_for_stone_up_to_three_and_passes_left() {
    for (initial_wood, expected_wood, expected_stone) in
        [(0, 0, 0), (1, 0, 1), (2, 0, 2), (3, 0, 3), (5, 2, 3)]
    {
        let mut game = game_with_band_d();
        put_in_hand(&mut game, 0, "D006");
        teleport_into_play(&mut game, 0, &["D100", "D105"]);
        game.public.players[0].supply.wood = initial_wood;
        game.public.players[0].supply.stone = 0;

        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "D006".to_string(),
            },
        })
        .unwrap_or_else(|e| panic!("D006 play failed with wood={initial_wood}: {e}"));

        let p0 = &game.public.players[0];
        assert_eq!(
            p0.supply.wood, expected_wood,
            "wood mismatch for initial_wood={initial_wood}"
        );
        assert_eq!(
            p0.supply.stone, expected_stone,
            "stone mismatch for initial_wood={initial_wood}"
        );
        assert!(
            !p0.played_cards.iter().any(|c| c == "D006"),
            "D006 must not remain in player 0's played_cards after pass-left"
        );
        assert!(
            game.cards.hands[1].iter().any(|c| c == "D006"),
            "D006 must pass to left neighbour (player 1) hand"
        );
    }
}

#[test]
fn d006_play_rejected_with_fewer_than_two_occupations() {
    let mut game = game_with_band_d();
    put_in_hand(&mut game, 0, "D006");
    teleport_into_play(&mut game, 0, &["D100"]);
    game.public.players[0].supply.wood = 3;

    let res = game.apply(Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D006".to_string(),
        },
    });
    assert!(
        res.is_err(),
        "D006 must fail when player has only 1 occupation"
    );
}

// =========================================================================
// D038 搾乳台 (Milking Stool)
// =========================================================================

#[test]
fn d038_definition_and_preset_exclusion() {
    let set = band_d_set();
    let card = set.definition("D038").expect("D038 registered in band_d");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert!(card.effects.contains(&CardEffect::Prerequisite {
        rule: CardRequirement::MinimumOccupations(2),
    }));
    assert!(card.effects.contains(&CardEffect::HarvestFieldGain {
        rule: HarvestFieldRule::AnimalCountThresholds {
            animal: Animal::Cattle,
            thresholds: [1, 3, 5],
            amounts: [1, 2, 3],
        },
        good: Good::Food,
        amount: 1,
    }));
    assert!(card.effects.contains(&CardEffect::EndGameBonus {
        rule: ScoreBonusRule::AnimalPerDivisor {
            animal: Animal::Cattle,
            divisor: 2,
        },
    }));

    let preset = verified_basic_card_set(2).unwrap();
    assert!(
        preset.definition("D038").is_none(),
        "D038 must stay out of the 2-player A/B preset"
    );
}

#[test]
fn d038_requires_two_occupations_and_one_wood() {
    let set = band_d_set();
    let card = set.definition("D038").unwrap();
    let mut p = Player::new(0, 0);
    p.supply.wood = 1;
    p.played_cards.push("D100".into());
    assert!(!can_play(&set, card, &p, 0), "1 occupation is insufficient");
    p.played_cards.push("D105".into());
    assert!(
        can_play(&set, card, &p, 0),
        "2 occupations + 1 wood satisfies D038"
    );
    p.supply.wood = 0;
    assert!(!can_play(&set, card, &p, 0), "0 wood cannot pay D038 cost");
}

#[test]
fn d038_harvest_field_phase_cattle_thresholds() {
    // Base food transition in round-4 fixture: start 10 + 2 (DayLaborer) - 4 (feed 2) = 8.
    // D038 adds 0/1/1/2/2/3/3 food for 0/1/2/3/4/5/6 cattle.
    for (cattle, expected_bonus_food) in [(0, 0), (1, 1), (2, 1), (3, 2), (4, 2), (5, 3), (6, 3)] {
        let mut game = round4_harvest_fixture(vec![vec![1, 2, 3, 4]]);
        teleport_into_play(&mut game, 0, &["D038"]);
        if cattle > 0 {
            game.public.players[0].pastures[0].animal = Some(Animal::Cattle);
            game.public.players[0].pastures[0].quantity = cattle;
        }

        game.apply_with_harvest_policy(
            Action {
                space: Space::DayLaborer,
                detail: Detail::None,
            },
            &SimpleHarvestDetails,
        )
        .unwrap();

        assert_eq!(
            game.public.players[0].supply.food,
            8 + expected_bonus_food,
            "D038 harvest food mismatch for cattle={cattle}"
        );
    }
}

#[test]
fn d038_harvest_ignores_sheep_and_boar() {
    let mut game = round4_harvest_fixture(vec![vec![1, 2], vec![3, 4]]);
    teleport_into_play(&mut game, 0, &["D038"]);
    game.public.players[0].pastures[0].animal = Some(Animal::Sheep);
    game.public.players[0].pastures[0].quantity = 4;
    game.public.players[0].pastures[1].animal = Some(Animal::Boar);
    game.public.players[0].pastures[1].quantity = 4;

    game.apply_with_harvest_policy(
        Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        },
        &SimpleHarvestDetails,
    )
    .unwrap();

    assert_eq!(
        game.public.players[0].supply.food, 8,
        "D038 must count only cattle, not sheep or boar"
    );
}

#[test]
fn d038_end_game_scoring_one_point_per_two_cattle() {
    let set = band_d_set();
    for (cattle, expected_bonus) in [(0, 0), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2), (6, 3)] {
        let mut p = Player::new(0, 0);
        p.played_cards.push("D038".to_string());
        if cattle > 0 {
            add_animals_in_pasture(&mut p, 1, vec![1, 2, 3, 4], Animal::Cattle, cattle);
        }
        // Also add non-cattle animals to confirm they do not contribute.
        add_animals_in_pasture(&mut p, 2, vec![6, 7], Animal::Sheep, 4);
        add_animals_in_pasture(&mut p, 3, vec![8, 9], Animal::Boar, 3);

        assert_eq!(
            end_game_bonus(&set, &p),
            expected_bonus,
            "D038 end_game_bonus mismatch for cattle={cattle}"
        );

        let mut base = p.clone();
        base.played_cards.clear();
        assert_eq!(
            score_with_cards(&p, &set).total - score_with_cards(&base, &set).total,
            expected_bonus,
            "score_with_cards delta must equal D038 bonus for cattle={cattle}"
        );
    }
}
