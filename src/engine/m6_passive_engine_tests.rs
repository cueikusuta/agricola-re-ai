use super::*;
use crate::cards::{
    play, verified_passive_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use crate::harvest::SimpleHarvestDetails;
use crate::pending::Transition;
fn activate(id: &str, p: &mut Player) {
    let set = CardSet {
        definitions: verified_passive_cards(),
    };
    let mut hand = vec![id.into()];
    play(
        &set,
        &mut hand,
        p,
        id,
        set.definition(id).unwrap().kind,
        1,
        0,
    )
    .unwrap();
}
#[test]
fn a012_capacity_with_stable() {
    let mut p = Player::new(0, 0);
    p.supply.clay = 1;
    activate("A012", &mut p);
    p.farm[2].stable = true;
    let pasture = Pasture {
        id: 0,
        cells: vec![2, 3],
        animal: None,
        quantity: 0,
    };
    assert_eq!(p.pasture_capacity(&pasture), 10);
}
#[test]
fn a075_discount_wood_in_major_cost() {
    let mut p = Player::new(0, 0);
    p.supply.stone = 2;
    activate("A075", &mut p);
    assert!(major_cost(&p, Improvement::Well).contains(&(Good::Wood, 0)));
}

fn a075_synth_card(id: &str, kind: CardKind, cost: Vec<(Good, u32)>) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.into(),
        kind,
        cost,
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn a075_game() -> Game {
    let a075 = verified_passive_cards()
        .into_iter()
        .find(|c| c.id == "A075")
        .expect("A075 definition must exist in verified_passive_cards");
    let mut definitions = vec![
        a075,
        a075_synth_card("occ1", CardKind::Occupation, vec![]),
        a075_synth_card("occ2", CardKind::Occupation, vec![]),
        a075_synth_card("occ3", CardKind::Occupation, vec![]),
        a075_synth_card("occ4", CardKind::Occupation, vec![]),
        a075_synth_card("wood_occ", CardKind::Occupation, vec![(Good::Wood, 2)]),
        a075_synth_card(
            "wood_minor_a",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 2)],
        ),
        a075_synth_card(
            "wood_minor_b",
            CardKind::MinorImprovement,
            vec![(Good::Wood, 1)],
        ),
        a075_synth_card(
            "clay_minor",
            CardKind::MinorImprovement,
            vec![(Good::Clay, 1)],
        ),
    ];
    // CardSet::validate(2) requires at least 7 cards of each kind per player (14 each).
    for i in 0..9 {
        definitions.push(a075_synth_card(
            &format!("occ_pad_{i}"),
            CardKind::Occupation,
            vec![],
        ));
    }
    for i in 0..10 {
        definitions.push(a075_synth_card(
            &format!("minor_pad_{i}"),
            CardKind::MinorImprovement,
            vec![],
        ));
    }
    let set = CardSet { definitions };
    let mut game = Game::with_cards(Config::default(), set).expect("game with A075 card set");
    for hand in &mut game.cards.hands {
        game.cards.undealt.append(hand);
    }
    game.public.active_player = 0;
    game.public.start_player = 0;
    game
}

fn a075_take_from_zones(game: &mut Game, id: &str) {
    game.cards.undealt.retain(|c| c != id);
    for hand in &mut game.cards.hands {
        hand.retain(|c| c != id);
    }
}

fn a075_give_hand(game: &mut Game, player: usize, id: &str) {
    a075_take_from_zones(game, id);
    game.cards.hands[player].push(id.into());
}

fn a075_place_played(game: &mut Game, player: usize, id: &str) {
    a075_take_from_zones(game, id);
    game.public.players[player].played_cards.push(id.into());
}

fn a075_reveal(game: &mut Game, card: RoundCard) {
    if !game.public.revealed.contains(&card) {
        let pos = game
            .hidden_round_deck
            .iter()
            .position(|&c| c == card)
            .expect("round card must be in hidden deck");
        let swapped = game.public.revealed[0];
        game.public.revealed[0] = card;
        game.hidden_round_deck[pos] = swapped;
    }
}

fn a075_apply(game: &mut Game, player: usize, action: Action) -> Result<Transition> {
    assert_eq!(game.public.active_player, player);
    game.apply_with_plans(action, None, None, &SimpleHarvestDetails)
}

fn a075_assert_err_unchanged(game: &mut Game, player: usize, action: Action) {
    assert_eq!(game.public.active_player, player);
    let before = (game.public.clone(), game.cards.clone());
    let result = game.apply_with_plans(action, None, None, &SimpleHarvestDetails);
    assert!(result.is_err());
    assert_eq!((game.public.clone(), game.cards.clone()), before);
}

fn a075_pass_p1(game: &mut Game, space: Space) {
    assert_eq!(
        a075_apply(
            game,
            1,
            Action {
                space,
                detail: Detail::None,
            },
        ),
        Ok(Transition::Completed)
    );
}

fn a075_play_minor_action(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    }
}

#[test]
fn a075_prereq_exact_boundary_3_ok_4_rejected_and_minors_excluded() {
    // 3 occupations + 1 played minor improvement satisfies "at most 3 occupations".
    {
        let mut game = a075_game();
        for occ in ["occ1", "occ2", "occ3"] {
            a075_place_played(&mut game, 0, occ);
        }
        a075_place_played(&mut game, 0, "clay_minor");
        a075_give_hand(&mut game, 0, "A075");
        game.public.players[0].supply.set(Good::Stone, 2);

        assert_eq!(
            a075_apply(&mut game, 0, a075_play_minor_action("A075")),
            Ok(Transition::Completed)
        );
        let p = &game.public.players[0];
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.card_points, 2);
        assert_eq!(p.improvement_wood_discount, 1);
        assert!(!game.cards.hands[0].iter().any(|id| id == "A075"));
        assert!(p.played_cards.iter().any(|id| id == "A075"));
    }

    // 4 occupations exceeds the prerequisite; the rejected play changes no state.
    {
        let mut game = a075_game();
        for occ in ["occ1", "occ2", "occ3", "occ4"] {
            a075_place_played(&mut game, 0, occ);
        }
        a075_give_hand(&mut game, 0, "A075");
        game.public.players[0].supply.set(Good::Stone, 2);

        a075_assert_err_unchanged(&mut game, 0, a075_play_minor_action("A075"));
    }
}

#[test]
fn a075_cost_payment_requires_exact_two_stone() {
    // 1 stone (1 short) fails atomically with no state change.
    {
        let mut game = a075_game();
        a075_give_hand(&mut game, 0, "A075");
        game.public.players[0].supply.set(Good::Stone, 1);

        a075_assert_err_unchanged(&mut game, 0, a075_play_minor_action("A075"));
    }

    // Exact 2 stone succeeds, moves A075 to played_cards, grants 2 points and -1 wood.
    {
        let mut game = a075_game();
        a075_give_hand(&mut game, 0, "A075");
        game.public.players[0].supply.set(Good::Stone, 2);

        assert_eq!(
            a075_apply(&mut game, 0, a075_play_minor_action("A075")),
            Ok(Transition::Completed)
        );
        let p = &game.public.players[0];
        assert_eq!(p.supply.stone, 0);
        assert_eq!(p.card_points, 2);
        assert_eq!(p.improvement_wood_discount, 1);
        assert!(!game.cards.hands[0].iter().any(|id| id == "A075"));
        assert!(p.played_cards.iter().any(|id| id == "A075"));
    }
}

#[test]
fn a075_timing_before_full_cost_after_discounted_and_permanent() {
    let mut game = a075_game();
    a075_give_hand(&mut game, 0, "A075");
    a075_give_hand(&mut game, 0, "wood_minor_a");
    a075_give_hand(&mut game, 0, "wood_minor_b");
    game.public.players[0].supply.set(Good::Wood, 4);
    game.public.players[0].supply.set(Good::Stone, 7);

    // Round 1, before A075: Joinery (2 wood + 2 stone) charges full 2 wood.
    a075_reveal(&mut game, RoundCard::MajorImprovement);
    assert_eq!(
        a075_apply(
            &mut game,
            0,
            Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: Improvement::Joinery,
                    instant_bake: 0,
                },
            },
        ),
        Ok(Transition::Completed)
    );
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.stone, 5);
    a075_pass_p1(&mut game, Space::DayLaborer);

    // Round 1, play A075: pays 2 stone and does not retroactively refund wood.
    assert_eq!(
        a075_apply(&mut game, 0, a075_play_minor_action("A075")),
        Ok(Transition::Completed)
    );
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.stone, 3);
    a075_pass_p1(&mut game, Space::Forest);

    // Round 2, after A075 (major): Well (1 wood + 3 stone) charges 0 wood + 3 stone.
    assert_eq!(game.public.round, 2);
    assert_eq!(
        a075_apply(
            &mut game,
            0,
            Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: Improvement::Well,
                    instant_bake: 0,
                },
            },
        ),
        Ok(Transition::Completed)
    );
    assert_eq!(game.public.players[0].supply.wood, 2);
    assert_eq!(game.public.players[0].supply.stone, 0);
    a075_pass_p1(&mut game, Space::DayLaborer);

    // Round 2, after A075 (minor, cost 2 wood): pays 1 wood (permanent, every improvement).
    assert_eq!(
        a075_apply(&mut game, 0, a075_play_minor_action("wood_minor_a")),
        Ok(Transition::Completed)
    );
    assert_eq!(game.public.players[0].supply.wood, 1);
    a075_pass_p1(&mut game, Space::Forest);

    // Round 3, after A075 (minor, cost 1 wood): floor at 0 wood even when supply is 0.
    assert_eq!(game.public.round, 3);
    game.public.players[0].supply.set(Good::Wood, 0);
    assert_eq!(
        a075_apply(&mut game, 0, a075_play_minor_action("wood_minor_b")),
        Ok(Transition::Completed)
    );
    assert_eq!(game.public.players[0].supply.wood, 0);
}

#[test]
fn a075_scope_excludes_fences_occupations_and_other_player() {
    // Fences are not improvements: 1-cell pasture needs the full 4 wood.
    {
        let mut game = a075_game();
        a075_give_hand(&mut game, 0, "A075");
        game.public.players[0].supply.set(Good::Stone, 2);
        assert_eq!(
            a075_apply(&mut game, 0, a075_play_minor_action("A075")),
            Ok(Transition::Completed)
        );
        a075_pass_p1(&mut game, Space::DayLaborer);

        a075_reveal(&mut game, RoundCard::Fencing);
        game.public.players[0].supply.set(Good::Wood, 3);
        a075_assert_err_unchanged(
            &mut game,
            0,
            Action {
                space: Space::Fencing,
                detail: Detail::Fence {
                    pastures: vec![vec![14]],
                },
            },
        );

        game.public.players[0].supply.set(Good::Wood, 4);
        assert_eq!(
            a075_apply(
                &mut game,
                0,
                Action {
                    space: Space::Fencing,
                    detail: Detail::Fence {
                        pastures: vec![vec![14]],
                    },
                },
            ),
            Ok(Transition::Completed)
        );
        assert_eq!(game.public.players[0].supply.wood, 0);
    }

    // Occupations are not improvements: wood_occ still charges the full 2 wood.
    {
        let mut game = a075_game();
        a075_give_hand(&mut game, 0, "A075");
        a075_give_hand(&mut game, 0, "wood_occ");
        game.public.players[0].supply.set(Good::Stone, 2);
        assert_eq!(
            a075_apply(&mut game, 0, a075_play_minor_action("A075")),
            Ok(Transition::Completed)
        );
        a075_pass_p1(&mut game, Space::DayLaborer);

        game.public.players[0].supply.set(Good::Wood, 1);
        a075_assert_err_unchanged(
            &mut game,
            0,
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "wood_occ".into(),
                },
            },
        );

        game.public.players[0].supply.set(Good::Wood, 2);
        assert_eq!(
            a075_apply(
                &mut game,
                0,
                Action {
                    space: Space::Lessons,
                    detail: Detail::PlayOccupation {
                        card_id: "wood_occ".into(),
                    },
                },
            ),
            Ok(Transition::Completed)
        );
        assert_eq!(game.public.players[0].supply.wood, 0);
    }

    // Other player does not benefit from P0's A075: Joinery costs full 2 wood.
    {
        let mut game = a075_game();
        a075_reveal(&mut game, RoundCard::MajorImprovement);
        a075_give_hand(&mut game, 0, "A075");
        game.public.players[0].supply.set(Good::Stone, 2);
        assert_eq!(
            a075_apply(&mut game, 0, a075_play_minor_action("A075")),
            Ok(Transition::Completed)
        );

        game.public.players[1].supply.set(Good::Wood, 2);
        game.public.players[1].supply.set(Good::Stone, 2);
        assert_eq!(
            a075_apply(
                &mut game,
                1,
                Action {
                    space: Space::MajorImprovement,
                    detail: Detail::Buy {
                        improvement: Improvement::Joinery,
                        instant_bake: 0,
                    },
                },
            ),
            Ok(Transition::Completed)
        );
        assert_eq!(game.public.players[1].supply.wood, 0);
        assert_eq!(game.public.players[1].supply.stone, 0);
    }
}
#[test]
fn b013_wooden_rooms_only() {
    let mut p = Player::new(0, 0);
    p.supply.stone = 1;
    p.supply.wood = 20;
    p.supply.reed = 4;
    activate("B013", &mut p);
    assert_eq!(room_build_cost(&p), 2);
    let old = p.supply.wood;
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.wood, old - 2);
    p.house = House::Clay;
    assert_eq!(room_build_cost(&p), 5);
}
#[test]
fn a088_fence_discount_per_action() {
    let mut p = Player::new(0, 0);
    activate("A088", &mut p);
    p.supply.wood = 1;
    assert!(single_cell_pasture(&p).is_some());
    build_pastures(&mut p, &[vec![14]], None).unwrap();
    assert_eq!(p.supply.wood, 0);
}
#[test]
fn b095_stone_cost_tracks_new_rooms() {
    let mut p = Player::new(0, 0);
    activate("B095", &mut p);
    p.farm[1].tile = Tile::Room;
    p.farm[6].tile = Tile::Room;
    assert!(major_cost(&p, Improvement::Well).contains(&(Good::Stone, 1)));
}
#[test]
fn b126_clay_room_cost_three() {
    let mut p = Player::new(0, 0);
    activate("B126", &mut p);
    p.house = House::Clay;
    p.supply.clay = 5;
    p.supply.reed = 2;
    assert_eq!(room_build_cost(&p), 3);
    build_room(&mut p, 1).unwrap();
    assert_eq!(p.supply.clay, 2);
}
