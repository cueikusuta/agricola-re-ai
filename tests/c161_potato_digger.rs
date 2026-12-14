//! C161 芋掘り (Potato Digger): 4-player-only occupation.
//!
//! On play, if the owner has at least 2/4/5 empty (unplanted, stone-free)
//! field tiles, immediately gain 1/2/3 vegetables (single highest matching
//! tier, non-cumulative).
//!
//! Spec: `data/bga-card-specs/C161.json`; BGA wiki `?p=2928`.

use agricola_re_ai::cards::{
    card_set_for_game, verified_band_c_cards, verified_basic_card_set, CardDefinition, CardEffect,
    CardKind, CardRequirement, CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Config, Crop, Game, Good, Space, Tile};

fn c161_card() -> CardDefinition {
    verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C161")
        .expect("C161 must be present in verified_band_c_cards")
}

fn four_player_game_with_c161() -> Game {
    let mut definitions = verified_band_c_cards();
    // Ensure enough dummy occupations/minors exist for a 4-player deal (28 each).
    let minors = definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .count();
    for i in 0..(28usize.saturating_sub(minors)) {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("M9C161_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let occupations = definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .count();
    for i in 0..(28usize.saturating_sub(occupations)) {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("O9C161_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let minor_ids: Vec<String> = definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .take(28)
        .collect();
    let mut occ_ids: Vec<String> = vec!["C161".to_owned()];
    occ_ids.extend(
        definitions
            .iter()
            .filter(|c| c.kind == CardKind::Occupation && c.id != "C161")
            .map(|c| c.id.clone())
            .take(27),
    );
    let mut hands = vec![Vec::new(); 4];
    for (seat, hand) in hands.iter_mut().enumerate() {
        hand.extend(occ_ids[seat * 7..(seat + 1) * 7].iter().cloned());
        hand.extend(minor_ids[seat * 7..(seat + 1) * 7].iter().cloned());
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 1,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        0,
    )
    .expect("4-player game with C161 must initialize");
    game.public.players[0].supply.food = 4;
    game
}

fn place_empty_fields(game: &mut Game, player_idx: usize, count: usize) {
    let mut placed = 0usize;
    for cell in &mut game.public.players[player_idx].farm {
        if placed == count {
            break;
        }
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
            placed += 1;
        }
    }
    assert_eq!(placed, count);
}

#[test]
fn c161_definition_and_player_count_eligibility() {
    let card = c161_card();
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::OnPlayGainByEmptyFields {
            good: Good::Vegetable,
            tiers
        } if tiers.as_slice() == [(2, 1), (4, 2), (5, 3)]
    )));

    // 4-player only: absent from 2/3-player pools and verified_basic_card_set.
    assert!(verified_basic_card_set(2)
        .expect("verified_basic_card_set(2) must build")
        .definition("C161")
        .is_none());
    assert!(card_set_for_game(2, true).definition("C161").is_none());
    assert!(card_set_for_game(3, true).definition("C161").is_none());
    assert!(card_set_for_game(4, true).definition("C161").is_some());
}

#[test]
fn c161_production_path_threshold_boundaries() {
    let cases = [
        (0usize, 0u32),
        (1, 0),
        (2, 1),
        (3, 1),
        (4, 2),
        (5, 3),
        (6, 3),
    ];
    for (empty_fields, expected_veg) in cases {
        let mut game = four_player_game_with_c161();
        place_empty_fields(&mut game, 0, empty_fields);

        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "C161".to_owned(),
            },
        })
        .expect("playing C161 via Lessons must succeed");

        assert_eq!(
            game.public.players[0].supply.vegetable, expected_veg,
            "production path with {empty_fields} empty fields should grant {expected_veg} vegetable(s)"
        );
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "C161"));
        game.validate()
            .expect("game state must stay valid after C161");
    }
}

#[test]
fn c161_production_path_excludes_sown_and_stone_fields() {
    let mut game = four_player_game_with_c161();
    // 4 empty fields + 1 sown grain field + 1 sown vegetable field + 1 stone field:
    // total fields = 7, but empty stone-free fields = 4 -> tier 2 (2 vegetables).
    let p = &mut game.public.players[0];
    p.farm[1].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[4].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[6].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    p.farm[7].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    p.farm[8].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    p.farm[8].field_stones = 1;

    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "C161".to_owned(),
        },
    })
    .expect("playing C161 via Lessons must succeed");

    assert_eq!(
        game.public.players[0].supply.vegetable, 2,
        "only the 4 empty stone-free fields count (tier 2 = 2 vegetables)"
    );
    game.validate()
        .expect("game state must stay valid after C161");
}
