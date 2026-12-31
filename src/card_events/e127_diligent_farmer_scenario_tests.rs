//! E127 勤勉な農夫 (Diligent Farmer) scenario tests driven through the real
//! engine occupation play path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/E127.json`): 得点カテゴリ3つ以上が最大値（4点）に達しているとき、
//! 部屋を1つ無料で建てられる。Cost: none. Printed points: 0.
//!
//! The card carries `CardEffect::OnPlayImmediateAction` with
//! `ImmediateOnPlayKind::E127DiligentFarmerFreeRoom`: on play, when at least
//! three scoring categories sit at their 4-point maximum (fields >= 5,
//! grain >= 8, vegetable >= 4, sheep >= 8, boar >= 7, cattle >= 6, pastures
//! >= 4, fenced stables >= 4), the owner may choose a legal free room site or decline.

use crate::cards::{verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Good, Space, Tile};
use crate::pending::{PendingKind, PendingResolution, Transition};

const CARD: &str = "E127";

fn take_seven(
    pool: &mut Vec<String>,
    used: &mut std::collections::BTreeSet<String>,
    first: Option<&str>,
) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = first {
        out.push(id.to_string());
        used.insert(id.to_string());
        if let Some(pos) = pool.iter().position(|c| c == id) {
            pool.remove(pos);
        }
    }
    let mut index = 0;
    while out.len() < 7 {
        assert!(index < pool.len(), "card pool ran out of cards");
        let id = pool[index].clone();
        index += 1;
        if used.contains(&id) {
            continue;
        }
        out.push(id.clone());
        used.insert(id);
    }
    *pool = pool[index..].to_vec();
    out
}

fn forced_hands(set: &CardSet, players: usize) -> Vec<Vec<String>> {
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut used: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
    let mut hands = Vec::new();
    for seat in 0..players {
        let first_occ = if seat == 0 { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, first_occ);
        let minor = take_seven(&mut minors, &mut used, None);
        hands.push([occ, minor].concat());
    }
    hands
}

fn game_with_e127_in_seat0_hand() -> Game {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    // The built-in two-player pool carries only A/B new-mechanism cards, so
    // E127 is added from the shared definition list.
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            crate::cards::verified_band_e_cards()
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    let hands = forced_hands(&set, 2);
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 127,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed")
}

fn room_count(game: &Game, player: usize) -> usize {
    game.public.players[player]
        .farm
        .iter()
        .filter(|cell| matches!(cell.tile, Tile::Room))
        .count()
}

fn play_e127(game: &mut Game) -> Transition {
    game.public.active_player = 0;
    let transition = game
        .apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .expect("E127 must be playable as an occupation at Lessons");
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    transition
}

#[test]
fn e127_builds_one_free_room_when_three_categories_are_maxed() {
    let mut game = game_with_e127_in_seat0_hand();
    let before = room_count(&game, 0);
    {
        let owner = &mut game.public.players[0];
        owner.supply.set(Good::Grain, 8);
        owner.supply.set(Good::Vegetable, 4);
        let mut placed_fields = 0;
        for cell in owner.farm.iter_mut() {
            if placed_fields == 5 {
                break;
            }
            if matches!(cell.tile, Tile::Empty) {
                cell.tile = Tile::Field {
                    crop: None,
                    remaining: 0,
                };
                placed_fields += 1;
            }
        }
        assert_eq!(
            placed_fields, 5,
            "five field tiles reach the 4-point maximum"
        );
    }
    let Transition::Paused(offer) = play_e127(&mut game) else {
        panic!("three maxed categories must expose a choice before building");
    };
    assert_eq!(room_count(&game, 0), before, "no automatic construction");
    let PendingKind::Custom {
        source_card,
        payload,
    } = &offer.kind
    else {
        panic!("expected an E127 room offer");
    };
    assert_eq!(source_card, CARD);
    assert_eq!(payload["action"], "optional_free_room");
    assert_eq!(payload["room_sites"], serde_json::json!([10]));
    let default = offer.kind.default_resolution().expect("legal default room");
    assert_eq!(
        default,
        PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "room_site": 10}),
        },
    );

    let mut declined = game.clone();
    assert_eq!(
        declined.resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        }),
        Ok(Transition::Completed),
    );
    assert_eq!(room_count(&declined, 0), before, "a decline builds nothing");

    let initial = game.public.clone();
    assert!(game
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": true, "room_site": 99}),
        })
        .is_err());
    assert_eq!(game.public, initial, "invalid site is atomic");
    assert!(game.has_pending());
    assert_eq!(
        game.resolve_pending_and_resume(default),
        Ok(Transition::Completed),
    );
    assert_eq!(
        room_count(&game, 0),
        before + 1,
        "three maxed scoring categories grant one free room"
    );
    assert_eq!(game.public.players[0].farm[10].tile, Tile::Room);
    for good in [Good::Wood, Good::Clay, Good::Reed, Good::Stone] {
        assert_eq!(
            game.public.players[0].supply.get(good),
            initial.players[0].supply.get(good),
            "no construction resource is paid"
        );
    }
}

#[test]
fn e127_builds_no_room_when_categories_are_below_the_maximum() {
    let mut game = game_with_e127_in_seat0_hand();
    let before = room_count(&game, 0);
    assert_eq!(play_e127(&mut game), Transition::Completed);
    assert_eq!(
        room_count(&game, 0),
        before,
        "with no maxed scoring categories the card grants no room"
    );
}

#[test]
fn e127_real_two_seat_wood_room_receipt_pays_e049_once_and_replays() {
    use crate::cards::{card_set_for_game, CardDefinition, CardEffect, PostPlayDestination};

    const OWNER_SETUP: &str = "E2E_SETUP_E127_GRAIN";
    const OTHER_SETUP: &str = "E2E_SETUP_E127_STONE";
    let mut set = card_set_for_game(2, true);
    assert!(set.definition(CARD).is_some());
    assert!(set.definition("E049").is_some());
    for (id, gains) in [
        (
            OWNER_SETUP,
            vec![(Good::Grain, 10), (Good::Vegetable, 5), (Good::Food, 30)],
        ),
        (OTHER_SETUP, vec![(Good::Stone, 1), (Good::Food, 10)]),
    ] {
        set.definitions.push(CardDefinition {
            use_limit: None,
            id: id.to_owned(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: gains
                .into_iter()
                .map(|(good, amount)| CardEffect::OnPlayGain { good, amount })
                .collect(),
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let featured = [CARD, OWNER_SETUP, OTHER_SETUP, "E049"];
    let mut hands = vec![
        vec![CARD.to_owned(), OWNER_SETUP.to_owned()],
        vec![OTHER_SETUP.to_owned(), "E049".to_owned()],
    ];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !featured.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = match (seat, kind) {
                (0, CardKind::Occupation) => 2,
                (1, CardKind::Occupation | CardKind::MinorImprovement) => 1,
                _ => 0,
            };
            hand.extend(pool.by_ref().take(7 - kept).map(|c| c.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 127,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let occ = |id: &str| Detail::PlayOccupation {
        card_id: id.to_owned(),
    };
    work(&mut game, 0, Space::Lessons, occ(OWNER_SETUP));
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 14 });
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 13 });
    work(&mut game, 1, Space::Lessons, occ(OTHER_SETUP));
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(
        &mut game,
        1,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E049".to_owned(),
        },
    );
    assert!(game.public.players[1]
        .played_cards
        .iter()
        .any(|id| id == "E049"));
    assert_eq!(game.public.players[1].supply.stone, 0);
    for (round, cell) in [(3, 12), (4, 11)] {
        assert_eq!(game.public.round, round);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
    }
    assert_eq!(game.public.round, 5);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Farmland, Detail::Plow { cell: 9 });
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.players[0].farm_fields(), 5);
    assert!(game.public.players[0].supply.grain >= 8);
    assert!(game.public.players[0].supply.vegetable >= 4);
    let before = game.public.players[1].supply.food;
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Lessons,
            detail: occ(CARD),
        })
        .unwrap()
    else {
        panic!("E127 should request the chosen free room");
    };
    assert_eq!(game.public.players[1].supply.food, before);
    assert_eq!(room_count(&game, 0), 2);
    let mut accept = game.clone();
    let mut decline = game;
    accept
        .resolve_pending_and_resume(offer.kind.default_resolution().unwrap())
        .unwrap();
    decline
        .resolve_pending_and_resume(PendingResolution::Custom {
            payload: serde_json::json!({"confirmed": false}),
        })
        .unwrap();
    assert_eq!(accept.public.round, 6);
    assert_eq!(decline.public.round, 6);
    assert_eq!(room_count(&accept, 0), 3);
    assert_eq!(room_count(&decline, 0), 2);
    assert_eq!(accept.public.players[1].supply.food, before + 1);
    assert_eq!(decline.public.players[1].supply.food, before);
    for finished in [accept, decline] {
        let restored = Game::load_json(&finished.save_json().unwrap()).unwrap();
        assert_eq!(restored.public, finished.public);
        assert_eq!(restored.state_hash(), finished.state_hash());
    }
}
