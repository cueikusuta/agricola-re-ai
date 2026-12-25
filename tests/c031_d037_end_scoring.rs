use agricola_re_ai::cards::{can_play, card_set_for_game, CardKind};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Game, Good, Pasture, Player, Space, Tile};
use agricola_re_ai::score::{score, score_with_cards};

fn dealt(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let ids = ["C031", "D037"];
    let mut hands = vec![vec![]; players];
    hands[0].extend(ids.map(String::from));
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut candidates = set
            .definitions
            .iter()
            .filter(|c| c.kind == kind && !ids.contains(&c.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let n = if seat == 0 && kind == CardKind::MinorImprovement {
                5
            } else {
                7
            };
            hand.extend(candidates.by_ref().take(n).map(|c| c.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players,
            seed: 1808,
            ..Config::default()
        },
        set,
        hands,
        0,
    )
    .unwrap()
}

fn play(id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor { card_id: id.into() },
    }
}

#[test]
fn writing_chamber_pays_two_wood_and_preserves_negative_categories_on_reload() {
    for players in 2..=4 {
        let mut g = dealt(players);
        assert!(g.apply(play("C031")).is_err());
        g.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap();
        while g.public.active_player != 0 {
            let choices = [
                Space::Fishing,
                Space::DayLaborer,
                Space::ReedBank,
                Space::ClayPit,
            ];
            let space = choices
                .into_iter()
                .find(|s| g.legal_spaces().contains(s))
                .unwrap();
            g.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        }
        g.apply(play("C031")).unwrap();
        let saved = g.save_json().unwrap();
        let restored = Game::load_json(&saved).unwrap();
        let p = &restored.public.players[0];
        assert_eq!(p.supply.wood, 1);
        assert_eq!(restored.save_json().unwrap(), saved);
        let base = score(p);
        let with = score_with_cards(agricola_re_ai::score::ScoringInput::new(p, restored.cards.hands[p.id].len()), &restored.card_set);
        assert_eq!(with.total, base.total + 7);
        assert_eq!(with.categories["unused"], base.categories["unused"]);
        assert_eq!(
            score_with_cards(agricola_re_ai::score::ScoringInput::new(&restored.public.players[1], restored.cards.hands[1].len()), &restored.card_set).categories
                ["card_bonus"],
            0
        );
    }
}

#[test]
fn sculpture_uses_strict_comparison_and_the_printed_cost_and_points() {
    for players in 2..=4 {
        let mut g = dealt(players);
        let sculpture = g.card_set.definition("D037").unwrap();
        let p = &mut g.public.players[0];
        p.supply.set(Good::Stone, 1);
        assert!(!can_play(&g.card_set, sculpture, p, 1, 0)); // 13 remaining, 13 unused
        let cell = p
            .farm
            .iter_mut()
            .find(|c| matches!(c.tile, Tile::Empty))
            .unwrap();
        cell.stable = true;
        assert!(can_play(&g.card_set, sculpture, p, 1, 0));
        assert!(!can_play(&g.card_set, sculpture, p, 2, 0));
        assert!(!can_play(&g.card_set, sculpture, p, 14, 0));
        let original_points = p.card_points;
        g.apply(play("D037")).unwrap();
        assert_eq!(g.public.players[0].card_points, original_points + 2);
        assert_eq!(g.public.players[0].supply.stone, 0);
    }
}

#[test]
fn writing_chamber_counts_penalties_without_netting_positive_scores() {
    let set = card_set_for_game(2, true);
    let mut p = Player::new(0, 0);
    for cell in &mut p.farm {
        if matches!(cell.tile, Tile::Empty) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
    }
    // Pasture/vegetables/crops/animals are still some negative categories.
    p.played_cards = vec!["C031".into(), "D037".into()];
    p.card_points = 2;
    let award = |p: &Player| score_with_cards(agricola_re_ai::score::ScoringInput::new(p, 0), &set).categories["card_bonus"];
    assert_eq!(award(&p), 6);
    p.supply.vegetable = 1;
    assert_eq!(award(&p), 5);
    p.supply.grain = 1;
    p.played_cards.push("D040".into());
    p.card_points -= 1; // The positive D037 still outweighs D040 in the card subtotal.
    assert_eq!(p.card_points, 1);
    assert_eq!(award(&p), 5);
    p.begging = 1;
    assert_eq!(award(&p), 7);

    p.begging = 0;
    p.played_cards.retain(|id| id != "D040");
    p.card_points = 2;
    p.farm[10].tile = Tile::Pasture { id: 0 };
    p.pastures.push(Pasture {
        id: 0,
        cells: vec![10],
        animal: Some(Animal::Cattle),
        quantity: 1,
    });
    p.pet = Some(Animal::Sheep);
    p.farm[11].stable = true;
    p.farm[11].stable_animal = Some(Animal::Boar);
    assert!(score(&p).categories.values().all(|points| *points >= 0));
    assert_eq!(award(&p), 0);
}
