//! Freebuff on_play gain chapter: A band (A054, A165).
//!
//! Only the printed on-play gain half is wired; the remaining triggers are
//! follow-ups documented in `PROGRESS.md`. These tests pin the card metadata,
//! the existing prerequisite gates, and the supply/animal delta through the
//! canonical play paths.

use agricola_re_ai::cards::{
    can_play, play, verified_band_a_cards, CardDefinition, CardEffect, CardKind, CardRequirement,
    CardSet, PostPlayDestination,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, Player, Space};

fn set() -> CardSet {
    CardSet {
        definitions: verified_band_a_cards(),
    }
}

fn occ(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn minor(id: &str) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_owned(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

#[test]
fn a054_has_max_three_occupations_and_gains_five_food() {
    let mut set = set();
    set.definitions
        .extend([occ("occ1"), occ("occ2"), occ("occ3"), occ("occ4")]);
    let card = set.definition("A054").unwrap();
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MaximumOccupations(3),
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 5,
            },
        ]
    );

    let mut player = Player::new(0, 0);
    player.played_cards = vec!["occ1".into(), "occ2".into(), "occ3".into()];
    assert!(can_play(&set, card, &player, 0, 0));
    play(
        &set,
        &mut vec!["A054".to_string()],
        &mut player,
        "A054",
        CardKind::MinorImprovement,
        0,
        0,
    )
    .unwrap();
    assert_eq!(player.supply.food, 5);

    let mut too_many = Player::new(0, 0);
    too_many.played_cards = vec!["occ1".into(), "occ2".into(), "occ3".into(), "occ4".into()];
    assert!(!can_play(&set, card, &too_many, 0, 0));
}

#[test]
fn a165_is_four_player_only_and_gains_one_wild_boar() {
    let mut set = set();
    let card = set.definition("A165").unwrap();
    assert_eq!(card.kind, CardKind::Occupation);
    assert_eq!(card.cost, vec![]);
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![
            CardEffect::Prerequisite {
                rule: CardRequirement::MinimumPlayers(4),
            },
            CardEffect::OnPlayGainAnimal {
                animal: Animal::Boar,
                amount: 1,
            },
        ]
    );

    for i in 0..28 {
        set.definitions.push(occ(&format!("filler_occ_{i}")));
        set.definitions.push(minor(&format!("filler_minor_{i}")));
    }
    let mut hands: Vec<Vec<String>> = (0..4)
        .map(|seat| {
            let mut h = Vec::with_capacity(14);
            for j in 0..7 {
                h.push(format!("filler_occ_{}", seat * 7 + j));
                h.push(format!("filler_minor_{}", seat * 7 + j));
            }
            h
        })
        .collect();
    hands[0][0] = "A165".to_string();

    let config = Config {
        players: 4,
        ..Config::default()
    };
    let mut game = Game::with_cards_and_hands(config, set, hands).unwrap();
    let seat = game.public.active_player;
    if seat != 0 {
        let swapped = std::mem::replace(&mut game.cards.hands[seat][0], "A165".to_string());
        game.cards.hands[0][0] = swapped;
    }
    let before_food = game.public.players[seat].supply.food;
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A165".to_string(),
        },
    })
    .unwrap();
    assert_eq!(game.public.players[seat].animal_count(Animal::Boar), 1);
    assert_eq!(game.public.players[seat].supply.food, before_food);
    assert_eq!(game.public.players[seat].played_cards, vec!["A165"]);
}
