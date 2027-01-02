//! D001 Zigzag Harrow is a traveling minor improvement whose optional
//! zigzag plow belongs to the owner: choose a completion or decline, and
//! only then does the card pass left.
use agricola_re_ai::cards::{card_set_for_game, CardEffect, PostPlayDestination};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Space, Tile};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};
use agricola_re_ai::{Config, Game};

const CARD: &str = "D001";
const FIELDS: [usize; 3] = [2, 7, 8];
const CANDIDATES: [usize; 2] = [1, 13];

fn game_with_d001(players: usize) -> Game {
    let set = card_set_for_game(players, true);
    let card = set
        .definition(CARD)
        .expect("D001 must be in the ordinary card set");
    // The pool conversion encodes pass-left either in the `post_play` field
    // or as a legacy `PostPlayPassLeft` effect; production `is_d001` accepts
    // both, and so does this assertion.
    assert!(
        card.post_play == PostPlayDestination::LeftNeighborHand
            || card
                .effects
                .iter()
                .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft))
    );

    (0..512)
        .find_map(|seed| {
            let config = Config {
                players,
                seed,
                ..Config::default()
            };
            let dealt = Game::with_cards(config.clone(), set.clone()).unwrap();
            dealt.cards.hands[0]
                .iter()
                .any(|id| id == CARD)
                .then(|| {
                    Game::with_cards_and_hands_with_start_player(
                        config,
                        set.clone(),
                        dealt.cards.hands,
                        0,
                    )
                    .unwrap()
                })
        })
        .expect("D001 must appear in an ordinary dealt hand for seat 0")
}

fn minor(card_id: &str) -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: card_id.into(),
        },
    }
}

fn take(game: &mut Game, space: Space) {
    game.apply(Action {
        space,
        detail: Detail::None,
    })
    .unwrap();
}

fn advance_until(game: &mut Game, mut predicate: impl FnMut(&Game) -> bool) {
    for _ in 0..288 {
        if predicate(game) {
            return;
        }
        let available = game.available_spaces();
        let filler = [
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
            Space::TravelingPlayers,
            Space::Grove,
            Space::Copse,
            Space::Hollow,
            Space::GrainSeeds,
        ]
        .into_iter()
        .find(|space| available.contains(space))
        .expect("an ordinary work space is available");
        take(game, filler);
    }
    panic!("failed to reach the requested farm state");
}

fn go_to(game: &mut Game, owner: usize, space: Space) {
    advance_until(game, |g| {
        g.public.active_player == owner && g.available_spaces().contains(&space)
    });
}

fn plow(game: &mut Game, owner: usize, cell: usize) {
    go_to(game, owner, Space::Farmland);
    game.apply(Action {
        space: Space::Farmland,
        detail: Detail::Plow { cell },
    })
    .unwrap();
}

fn field_cells(game: &Game, owner: usize) -> Vec<usize> {
    game.public.players[owner]
        .farm
        .iter()
        .enumerate()
        .filter_map(|(index, cell)| matches!(cell.tile, Tile::Field { .. }).then_some(index))
        .collect()
}

fn assert_passed_left(game: &Game, owner: usize) {
    let recipient = (owner + 1) % game.config.players;
    for (seat, hand) in game.cards.hands.iter().enumerate() {
        assert_eq!(
            hand.iter().any(|id| id == CARD),
            seat == recipient,
            "D001 must pass to the left neighbour at seat {recipient}"
        );
    }
    assert!(game
        .public
        .players
        .iter()
        .all(|p| p.played_cards.iter().all(|id| id != CARD)));
    game.validate().unwrap();
}

fn assert_replays(game: &Game) {
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(restored.log.events, game.log.events);
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.log.events, game.log.events);
}

/// Build the exact three-field L plus one wood through ordinary actions,
/// then return the game at a non-final Meeting Place turn for seat 0.
fn ready_game(players: usize) -> Game {
    let mut game = game_with_d001(players);
    for cell in FIELDS {
        plow(&mut game, 0, cell);
    }
    assert_eq!(field_cells(&game, 0), FIELDS);
    assert_eq!(
        agricola_re_ai::pass_left_special_ops::zigzag_plow_candidates(&game.public.players[0]),
        CANDIDATES
    );
    if game.public.players[0].supply.wood == 0 {
        go_to(&mut game, 0, Space::Forest);
        take(&mut game, Space::Forest);
    }
    advance_until(&mut game, |g| {
        g.public.active_player == 0
            && g.available_spaces().contains(&Space::MeetingPlace)
            && !g.will_harvest_after_work()
            && g.cards.hands[0].iter().any(|id| id == CARD)
            && g.public.players[0].supply.wood >= 1
    });
    assert_eq!(field_cells(&game, 0), FIELDS);
    game
}

#[test]
fn d001_owner_chooses_a_candidate_or_declines_before_passing_left() {
    for players in [2, 3] {
        let mut game = ready_game(players);
        let before_play = game.save_json().unwrap();
        let wood_before = game.public.players[0].supply.wood;

        let Transition::Paused(decision) = game.apply_with_decisions(minor(CARD)).unwrap() else {
            panic!("a payable zigzag completion must pause for the owner's choice");
        };
        assert_eq!(decision.player, 0);
        assert_eq!(
            decision.kind,
            PendingKind::PlowFields {
                source_card: CARD.into(),
                valid_sites: CANDIDATES.to_vec(),
                amount: 1,
                trigger_space: Space::MeetingPlace,
                once_per_game: false,
                cost: None,
            }
        );
        // The wood cost is paid at play; the optional plow itself is free
        // and has not happened yet. The card is in play, not yet passed.
        assert_eq!(game.public.players[0].supply.wood, wood_before - 1);
        assert_eq!(field_cells(&game, 0), FIELDS);
        assert!(game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == CARD));
        assert!(game.cards.hands.iter().flatten().all(|id| id != CARD));
        let pending_supply = game.public.players[0].supply.clone();
        let pending_save = game.save_json().unwrap();

        // A save taken at the pause reloads with the same offer.
        let restored = Game::load_json(&pending_save).unwrap();
        assert_eq!(restored.pending(), game.pending());
        assert_eq!(restored.state_hash(), game.state_hash());

        // Unoffered, duplicated, and over-count selections are refused
        // without consuming the offer.
        for site_indices in [vec![0, 0], vec![0, 1], vec![2], vec![99]] {
            let mut branch = Game::load_json(&pending_save).unwrap();
            assert!(
                branch
                    .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                    .is_err()
            );
            assert_eq!(branch.save_json().unwrap(), pending_save);
        }

        let branches: Vec<(Vec<usize>, Vec<usize>)> = vec![
            (Vec::new(), FIELDS.to_vec()),
            (vec![0], vec![1, 2, 7, 8]),
            (vec![1], vec![2, 7, 8, 13]),
        ];
        for (site_indices, expected_fields) in branches {
            let mut branch = Game::load_json(&pending_save).unwrap();
            let transition = branch
                .resolve_pending_and_resume(PendingResolution::PlowFields { site_indices })
                .unwrap();
            assert!(matches!(transition, Transition::Completed));
            assert_eq!(field_cells(&branch, 0), expected_fields);
            assert_eq!(branch.public.players[0].supply.wood, pending_supply.wood);
            assert_eq!(branch.public.players[0].supply.food, pending_supply.food);
            assert_passed_left(&branch, 0);
            assert_replays(&branch);
        }

        // The one-shot simulator path keeps its deterministic default: the
        // first offered candidate, then pass left.
        let mut headless = Game::load_json(&before_play).unwrap();
        headless.apply(minor(CARD)).unwrap();
        assert_eq!(field_cells(&headless, 0), [1, 2, 7, 8]);
        assert_passed_left(&headless, 0);
        assert_replays(&headless);
    }
}

#[test]
fn d001_without_a_completion_completes_immediately_and_passes_left() {
    let mut game = game_with_d001(2);
    // [1, 2, 6] is an L-tromino whose only S/Z completion would be cell 0,
    // which holds the starting room, so there is nothing to offer.
    for cell in [1, 2, 6] {
        plow(&mut game, 0, cell);
    }
    assert!(
        agricola_re_ai::pass_left_special_ops::zigzag_plow_candidates(&game.public.players[0])
            .is_empty()
    );
    if game.public.players[0].supply.wood == 0 {
        go_to(&mut game, 0, Space::Forest);
        take(&mut game, Space::Forest);
    }
    advance_until(&mut game, |g| {
        g.public.active_player == 0
            && g.available_spaces().contains(&Space::MeetingPlace)
            && !g.will_harvest_after_work()
            && g.cards.hands[0].iter().any(|id| id == CARD)
            && g.public.players[0].supply.wood >= 1
    });
    let wood_before = game.public.players[0].supply.wood;
    assert!(matches!(
        game.apply_with_decisions(minor(CARD)).unwrap(),
        Transition::Completed
    ));
    assert_eq!(field_cells(&game, 0), [1, 2, 6]);
    assert_eq!(game.public.players[0].supply.wood, wood_before - 1);
    assert_passed_left(&game, 0);
    assert_replays(&game);
}
