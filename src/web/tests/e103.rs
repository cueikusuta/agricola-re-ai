use super::replay::assert_session_replay;
use super::*;
use crate::card_stack::{get_stack, CardStackToken};
use crate::cards::{card_set_for_game, CardDefinition, CardKind, CardSet, PostPlayDestination};
use crate::model::{Animal, Good};

/// A real 2-player Web Session whose only special card is the registered E103
/// definition in seat 0's hand; all other cards are inert fillers so no other
/// card effect can open a decision or alter the pile.
fn e103_web_session() -> Session {
    let config = Config {
        players: 2,
        seed: 0xE103,
        additional_action_space_enabled: false,
    };
    let e103 = card_set_for_game(2, true)
        .definition("E103")
        .expect("E103 must be in the implemented card set")
        .clone();
    let mut definitions = vec![e103];
    let mut hands = vec![vec!["E103".to_owned()], Vec::new()];
    for kind in [CardKind::MinorImprovement, CardKind::Occupation] {
        for (seat, hand) in hands.iter_mut().enumerate() {
            let num = if kind == CardKind::Occupation && seat == 0 {
                6
            } else {
                7
            };
            for index in 0..num {
                let id = format!("E103_WEB_{kind:?}_{seat}_{index}");
                definitions.push(CardDefinition {
                    id: id.clone(),
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
                hand.push(id);
            }
        }
    }
    let game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        CardSet { definitions },
        hands,
        0,
    )
    .expect("E103 Web scenario must be constructible");
    let mut session = Session::new(config).expect("Session must be constructible");
    session.game = game;
    session
}

fn pile(session: &Session) -> Vec<Good> {
    get_stack(&session.game.public.card_stacks, 0, "E103")
        .map(|stack| {
            stack
                .items
                .iter()
                .filter_map(|token| match token {
                    CardStackToken::Good(good) => Some(*good),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

fn play_first_legal(session: &mut Session, candidates: &[Space]) -> Space {
    let legal = session.view()["legal"].clone();
    let space = candidates
        .iter()
        .copied()
        .find(|candidate| {
            legal
                .as_array()
                .is_some_and(|items| items.contains(&json!(candidate)))
        })
        .unwrap_or_else(|| panic!("none of {candidates:?} is legal: {legal}"));
    session
        .play(&json!({"space": space, "detail": "None"}))
        .unwrap_or_else(|e| panic!("playing {space:?} must succeed: {e}"));
    space
}

fn wolf_decision(session: &Session, good: &str) -> u64 {
    let decision = session.view()["decision"].clone();
    assert_eq!(decision["type"], "wolf_take_top", "decision: {decision}");
    assert_eq!(decision["source_card"], "E103");
    assert_eq!(decision["player"], 0);
    assert_eq!(decision["good"], good);
    decision["decision_id"].as_u64().expect("decision_id")
}

fn resolve_wolf(session: &mut Session, id: u64, accept: bool) {
    let before = session.view();
    // Stale id and malformed payload must not change the paused state.
    assert!(session
        .resolve_decision(&json!({"decision_id": id + 1, "accept": accept}))
        .is_err());
    assert!(session
        .resolve_decision(&json!({"decision_id": id, "accept": "yes"}))
        .is_err());
    assert_eq!(session.view(), before);
    session
        .resolve_decision(&json!({"decision_id": id, "accept": accept}))
        .unwrap_or_else(|e| panic!("resolving E103 offer must succeed: {e}"));
}

#[test]
fn e103_web_wolf_offer_preserves_order_decline_housing_and_replay() {
    let mut session = e103_web_session();
    assert_eq!(pile(&session), Vec::<Good>::new());

    // Genuine on-play: Lessons piles clay, wood, grain bottom-to-top.
    session
        .play(&json!({
            "space": "lessons",
            "detail": {"PlayOccupation": {"card_id": "E103"}}
        }))
        .unwrap();
    assert_eq!(pile(&session), vec![Good::Clay, Good::Wood, Good::Grain]);
    assert_eq!(session.game.public.players[0].animal_count(Animal::Boar), 0);
    assert_session_replay(&mut session);

    // Non-matching gain (wood while grain is on top) opens no Web decision.
    let wood_before = session.game.public.players[0].supply.get(Good::Wood);
    play_first_legal(
        &mut session,
        &[Space::Forest, Space::Copse, Space::Grove, Space::Hollow],
    );
    assert!(
        session.view().get("decision").is_none(),
        "no offer on a mismatch"
    );
    assert!(session.game.public.players[0].supply.get(Good::Wood) > wood_before);
    assert_eq!(pile(&session), vec![Good::Clay, Good::Wood, Good::Grain]);

    // Matching grain gain offers the top good; accepting moves it and grants
    // one boar through normal animal accommodation (empty pet slot).
    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    play_first_legal(&mut session, &[Space::GrainSeeds]);
    let id = wolf_decision(&session, "grain");
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before + 1
    );
    resolve_wolf(&mut session, id, true);
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before + 2
    );
    assert_eq!(session.game.public.players[0].pet, Some(Animal::Boar));
    assert_eq!(session.game.public.players[0].animal_count(Animal::Boar), 1);
    assert_eq!(pile(&session), vec![Good::Clay, Good::Wood]);
    assert_session_replay(&mut session);

    // Wood now on top: declining leaves both the pile and the livestock alone.
    let wood_before = session.game.public.players[0].supply.get(Good::Wood);
    play_first_legal(
        &mut session,
        &[Space::Forest, Space::Copse, Space::Grove, Space::Hollow],
    );
    let id = wolf_decision(&session, "wood");
    assert!(session.game.public.players[0].supply.get(Good::Wood) > wood_before);
    resolve_wolf(&mut session, id, false);
    assert!(session.game.public.players[0].supply.get(Good::Wood) - wood_before <= 3);
    assert_eq!(session.game.public.players[0].animal_count(Animal::Boar), 1);
    assert_eq!(pile(&session), vec![Good::Clay, Good::Wood]);
    assert_session_replay(&mut session);

    // Accepting the exposed wood leaves clay as the last item.
    let wood_before = session.game.public.players[0].supply.get(Good::Wood);
    play_first_legal(
        &mut session,
        &[Space::Copse, Space::Grove, Space::Hollow, Space::Forest],
    );
    let id = wolf_decision(&session, "wood");
    resolve_wolf(&mut session, id, true);
    assert!(session.game.public.players[0].supply.get(Good::Wood) >= wood_before + 1);
    assert_eq!(pile(&session), vec![Good::Clay]);
    // The pet slot is already occupied and there is no pasture/stable, so the
    // second boar is returned to the general supply by normal accommodation.
    assert_eq!(session.game.public.players[0].animal_count(Animal::Boar), 1);
    assert_session_replay(&mut session);

    // Accepting the last clay empties the pile and removes the stack entry.
    let clay_before = session.game.public.players[0].supply.get(Good::Clay);
    play_first_legal(&mut session, &[Space::ClayPit]);
    let id = wolf_decision(&session, "clay");
    resolve_wolf(&mut session, id, true);
    assert!(session.game.public.players[0].supply.get(Good::Clay) >= clay_before + 2);
    assert_eq!(pile(&session), Vec::<Good>::new());
    assert!(get_stack(&session.game.public.card_stacks, 0, "E103").is_none());
    assert_session_replay(&mut session);

    // Empty pile: a later matching grain gain opens no offer.
    let grain_before = session.game.public.players[0].supply.get(Good::Grain);
    play_first_legal(&mut session, &[Space::GrainSeeds]);
    assert!(
        session.view().get("decision").is_none(),
        "empty pile must not trigger"
    );
    assert_eq!(
        session.game.public.players[0].supply.get(Good::Grain),
        grain_before + 1
    );
    assert_eq!(session.game.public.players[0].animal_count(Animal::Boar), 1);
    assert_session_replay(&mut session);
}
