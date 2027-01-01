//! E096 長老 (Elder) scenario tests driven through the real engine occupation
//! play path.
//!
//! Printed text (ledger `data/bga-card-base-ledger.csv`, spec
//! `data/bga-card-specs/E096.json`): ラウンド1の労働フェイズ開始時、人物を置かずにこの
//! カードを出すことができる。Cost: none. Printed points: 0.
//!
//! The definition carries `CardEffect::FreePlayRoundOneLaborStart`. The
//! free-play offer is queued at the R1 work opening through the ordinary
//! round-space choice channel. Accepting plays only E096 at zero cost;
//! declining retains its hand card, which may later be played at Lessons.

use crate::cards::{verified_basic_card_set, CardKind, CardSet};
use crate::engine::{Action, Detail};
use crate::harvest::SimpleHarvestDetails;
use crate::model::{Config, Game, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};

const CARD: &str = "E096";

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

fn forced_hands(set: &CardSet, players: usize, owner: usize) -> Vec<Vec<String>> {
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    occs.retain(|id| id != CARD);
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
        let first_occ = if seat == owner { Some(CARD) } else { None };
        let occ = take_seven(&mut occs, &mut used, first_occ);
        let minor = take_seven(&mut minors, &mut used, None);
        hands.push([occ, minor].concat());
    }
    hands
}

fn game_with_e096_in_hand(owner: usize) -> Game {
    let mut set = verified_basic_card_set(2).expect("verified card set");
    // The built-in two-player pool carries only A/B new-mechanism cards, so
    // E096 is added from the shared definition list.
    if set.definition(CARD).is_none() {
        set.definitions.extend(
            crate::cards::new_mechanism_card_definitions(2)
                .into_iter()
                .filter(|card| card.id == CARD),
        );
    }
    let hands = forced_hands(&set, 2, owner);
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 96,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("game creation must succeed")
}

fn game_with_e096_in_seat0_hand() -> Game {
    game_with_e096_in_hand(0)
}

fn decline_opening(game: &mut Game) {
    game.resolve_pending_and_resume(PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    })
    .expect("the owner can decline the free opening play");
    assert!(game.pending().is_none());
}

#[test]
fn e096_plays_at_lessons_and_grants_nothing_else() {
    let mut game = game_with_e096_in_seat0_hand();
    decline_opening(&mut game);
    let before = game.public.players[0].supply.clone();
    assert_eq!(game.public.active_player, 0);
    assert_eq!(
        game.apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails
        ),
        Ok(Transition::Completed),
        "E096 must be playable as an occupation at Lessons"
    );
    let owner = &game.public.players[0];
    assert!(
        owner.played_cards.iter().any(|id| id == CARD),
        "E096 enters the played area"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == CARD),
        "E096 leaves the hand"
    );
    assert_eq!(owner.supply.food, before.food, "no food changes hands");
    assert_eq!(owner.supply.wood, before.wood);
    assert_eq!(owner.supply.grain, before.grain);
    assert_eq!(
        owner.card_points, 0,
        "E096 has no printed or immediate points"
    );
    assert!(game.pending.is_none(), "E096 opens no decision");
}

/// E096-not-round1: after a real R1 decline and ordinary placements, the
/// card plays as a normal occupation in R2, consuming one person.
#[test]
fn e096_round2_plays_as_ordinary_occupation_with_no_refire() {
    let mut game = game_with_e096_in_seat0_hand();
    decline_opening(&mut game);
    for space in [
        Space::DayLaborer,
        Space::Forest,
        Space::Fishing,
        Space::ClayPit,
    ] {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert!(game.pending().is_none());
    let before = game.public.players[0].supply.clone();
    assert_eq!(game.public.active_player, 0);
    assert_eq!(
        game.apply_with_plans(
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: CARD.into(),
                },
            },
            None,
            None,
            &SimpleHarvestDetails
        ),
        Ok(Transition::Completed),
        "E096 must be playable as an ordinary occupation in round 2"
    );
    let owner = &game.public.players[0];
    assert!(
        owner.played_cards.iter().any(|id| id == CARD),
        "E096 enters the played area in round 2"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == CARD),
        "E096 leaves the hand in round 2"
    );
    assert_eq!(owner.supply.food, before.food, "no food changes in round 2");
    assert_eq!(owner.supply.wood, before.wood);
    assert_eq!(owner.supply.grain, before.grain);
    assert_eq!(owner.card_points, 0, "E096 grants no points in round 2");
    assert!(game.pending.is_none(), "E096 opens no decision in round 2");
    assert_eq!(game.public.workers_placed[0], 1);
    let replay = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn e096_real_round_one_free_play_is_owner_only_atomic_and_replayable() {
    for owner in [0, 1] {
        let game = game_with_e096_in_hand(owner);
        assert_eq!(game.public.round, 1);
        assert_eq!(game.public.active_player, 0);
        assert_eq!(game.public.workers_placed, vec![0, 0]);
        assert!(game.public.used.is_empty());
        let pending = game.pending().expect("real R1 opening offer");
        assert_eq!(pending.player, owner);
        assert!(
            matches!(&pending.kind, PendingKind::RoundSpace { round: 1, entries }
            if entries.len() == 1 && entries[0].card_id == CARD)
        );
        let saved = game.save_json().unwrap();
        let replay = Game::load_json(&saved).unwrap();
        assert_eq!(replay.public, game.public);
        assert_eq!(replay.pending(), game.pending());
        let wrong_card = game.cards.hands[owner]
            .iter()
            .find(|id| {
                *id != CARD
                    && game
                        .card_set
                        .definition(id)
                        .is_some_and(|card| card.kind == CardKind::Occupation)
            })
            .unwrap()
            .clone();
        let mut invalid = replay.clone();
        assert!(
            invalid
                .resolve_pending_and_resume(PendingResolution::RoundSpace {
                    entry: 0,
                    detail: Some(Detail::PlayOccupation {
                        card_id: wrong_card
                    }),
                })
                .is_err(),
            "the reservation cannot play a different occupation"
        );
        assert_eq!(invalid.save_json().unwrap(), saved);

        for accept in [false, true] {
            let mut branch = replay.clone();
            let detail = accept.then(|| Detail::PlayOccupation {
                card_id: CARD.into(),
            });
            branch
                .resolve_pending_and_resume(PendingResolution::RoundSpace { entry: 0, detail })
                .unwrap();
            assert_eq!(branch.public.round, 1);
            assert_eq!(branch.public.active_player, 0);
            assert_eq!(branch.public.workers_placed, vec![0, 0]);
            assert_eq!(branch.public.work_quota, game.public.work_quota);
            assert!(branch.public.used.is_empty());
            for seat in 0..2 {
                assert_eq!(
                    branch.public.players[seat].supply,
                    game.public.players[seat].supply
                );
            }
            assert_eq!(
                branch.public.players[owner]
                    .played_cards
                    .iter()
                    .any(|id| id == CARD),
                accept
            );
            assert_eq!(
                branch.cards.hands[owner].iter().any(|id| id == CARD),
                !accept
            );
            assert!(!branch.public.players[1 - owner]
                .played_cards
                .iter()
                .any(|id| id == CARD));
            assert!(branch.pending().is_none());
            assert!(!branch.public.players[owner]
                .round_space_deliveries
                .contains_key(&1));
            let after = branch.save_json().unwrap();
            let final_replay = Game::load_json(&after).unwrap();
            assert_eq!(final_replay.public, branch.public);
            assert_eq!(final_replay.state_hash(), branch.state_hash());
            assert_eq!(final_replay.cards.hands, branch.cards.hands);
            assert_eq!(final_replay.pending(), branch.pending());
        }
    }
}

#[test]
fn e096_web_session_opening_accept_decline_and_wrong_answer() {
    use crate::web::Session;
    use serde_json::json;

    let game = game_with_e096_in_seat0_hand();
    let mut initial = Session::new(game.config.clone()).unwrap();
    let mut wrapper = initial.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    initial.import_save(&wrapper).unwrap();
    let before = initial.export_save().unwrap();
    let offer = initial.view()["decision"].clone();
    assert_eq!(offer["type"], "e096_free_play");
    assert_eq!(offer["player"], 0);
    assert_eq!(offer["source_card"], CARD);
    for bad in [
        json!({"decision_id":offer["decision_id"].as_u64().unwrap() + 1,"e096_play":true}),
        json!({"decision_id":offer["decision_id"],"e096_play":"yes"}),
        json!({"decision_id":offer["decision_id"],"e096_play":true,"card_id":"A085"}),
    ] {
        assert!(initial.resolve_decision(&bad).is_err());
        assert_eq!(initial.export_save().unwrap(), before);
    }
    for accept in [false, true] {
        let mut session = Session::new(game.config.clone()).unwrap();
        session.import_save(&before).unwrap();
        assert_eq!(session.view()["decision"], offer);
        session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"e096_play":accept}))
            .unwrap();
        let after = session.export_save().unwrap();
        let loaded = Game::load_json(&after["game"].to_string()).unwrap();
        assert_eq!(loaded.public.workers_placed, vec![0, 0]);
        assert_eq!(loaded.public.active_player, 0);
        assert_eq!(
            loaded.public.players[0].supply,
            game.public.players[0].supply
        );
        assert_eq!(
            loaded.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == CARD),
            accept
        );
        assert_eq!(loaded.cards.hands[0].iter().any(|id| id == CARD), !accept);
        assert!(loaded.pending().is_none());
        assert!(session
            .resolve_decision(&json!({"decision_id":offer["decision_id"],"e096_play":accept}))
            .is_err());
        assert_eq!(session.export_save().unwrap(), after);
    }
}

fn assert_e096_hidden_from_opponent(game: &Game, owner: usize, accepted: bool) {
    let other = 1 - owner;
    let observation = game.observation(other).unwrap();
    let cached = game.observation_cached(other, &mut None).unwrap();
    assert_eq!(observation.public, cached.public);
    assert!(observation
        .public
        .card_uses
        .keys()
        .all(|key| !key.starts_with("E096:work_start_offer:")));
    assert!(observation.public.players.iter().all(|player| player
        .round_space_deliveries
        .values()
        .flatten()
        .all(|entry| entry.card_id != CARD)));
    assert_eq!(
        observation.public.players[owner]
            .played_cards
            .iter()
            .any(|id| id == CARD),
        accepted
    );
    assert!(!observation.hand.iter().any(|id| id == CARD));
    assert_eq!(game.observation(owner).unwrap().public, game.public);
}

#[test]
fn e096_private_opening_projection_is_hidden_during_offer_decline_and_replay() {
    use crate::web::Session;
    use serde_json::json;

    for owner in [0, 1] {
        let game = game_with_e096_in_hand(owner);
        assert_e096_hidden_from_opponent(&game, owner, false);
        let pending_save = game.save_json().unwrap();
        let replay = Game::load_json(&pending_save).unwrap();
        assert_e096_hidden_from_opponent(&replay, owner, false);
        assert!(replay.pending().is_some());
        let mut opening_history = None;
        if owner == 1 {
            let mut session = Session::new(game.config.clone()).unwrap();
            let mut wrapper = session.export_save().unwrap();
            wrapper["game"] = serde_json::from_str(&pending_save).unwrap();
            session.import_save(&wrapper).unwrap();
            let view = session.view();
            assert!(view["decision"].is_null());
            assert_eq!(view["public"], json!(game.observation(0).unwrap().public));
            opening_history = Some(view["last_actions"].clone());
        }
        for accept in [false, true] {
            let mut branch = replay.clone();
            branch
                .resolve_pending_and_resume(PendingResolution::RoundSpace {
                    entry: 0,
                    detail: accept.then(|| Detail::PlayOccupation {
                        card_id: CARD.into(),
                    }),
                })
                .unwrap();
            assert_e096_hidden_from_opponent(&branch, owner, accept);
            let saved = branch.save_json().unwrap();
            let reloaded = Game::load_json(&saved).unwrap();
            assert_e096_hidden_from_opponent(&reloaded, owner, accept);
            if owner == 1 {
                let mut session = Session::new(game.config.clone()).unwrap();
                let mut wrapper = session.export_save().unwrap();
                wrapper["game"] = serde_json::from_str(&saved).unwrap();
                session.import_save(&wrapper).unwrap();
                let view = session.view();
                assert!(view["decision"].is_null());
                assert_eq!(
                    view["public"],
                    json!(reloaded.observation(0).unwrap().public)
                );
                assert_eq!(
                    Some(view["last_actions"].clone()),
                    opening_history,
                    "the hidden opening choice must not appear in the opponent's action history"
                );
                assert_eq!(session.export_save().unwrap()["game"], wrapper["game"]);
            }
        }
    }
}
