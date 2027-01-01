//! A090 鋤職人 (Plow Driver) scenario tests through the real game engine and
//! the canonical Web session view.
//!
//! Printed rule (ledger `data/bga-card-base-ledger.csv` row A090 and
//! `data/bga-card-specs/A090.json`): at each round start, while the owner
//! lives in a stone house, the owner may pay 1 food to plow exactly 1 field.
//! Wood/clay houses, insufficient food and a farm with no legal empty field
//! cell produce no offer; declining consumes the round's offer without paying
//! or plowing; the next round offers again. The offer uses the existing
//! round-space owner-choice queue (`PendingKind::RoundSpace`, D091 paid-plow
//! shape), with the human owner choosing a cell or declining and the
//! headless/CPU default declining.

use crate::cards::{
    card_set_for_game, verified_round_start_cards, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, House, Space, Tile};
use crate::pending::{PendingKind, PendingResolution, Transition};

fn a090_definition() -> CardDefinition {
    verified_round_start_cards()
        .into_iter()
        .find(|card| card.id == "A090")
        .expect("A090 must be defined in verified_round_start_cards")
}

/// A 2-player game whose seat `owner` has A090 in the played area with the
/// requested house and food stock. The card is excluded from the live deal
/// pool by `has_unwired_gameplay_effect` (kept as-is by this change), so the
/// definition is injected explicitly, matching the ch06 dormancy suite.
fn a090_game(owner: usize, house: House, food: u32) -> Game {
    let mut game = Game::with_cards(
        Config {
            players: 2,
            seed: 90,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("A090 test game setup");
    let mut set = game.card_set.card_set().clone();
    if set.definition("A090").is_none() {
        set.definitions.push(a090_definition());
    }
    game.replace_card_set(set);
    let player = &mut game.public.players[owner];
    player.played_cards.push("A090".to_string());
    player.house = house;
    player.supply.food = food;
    game
}

const SETUP_ID: &str = "TEST_A090_SETUP";

fn setup_occupation() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: SETUP_ID.to_owned(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::OnPlayGain {
                good: Good::Clay,
                amount: 2,
            },
            CardEffect::OnPlayGain {
                good: Good::Reed,
                amount: 2,
            },
            CardEffect::OnPlayGain {
                good: Good::Stone,
                amount: 3,
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 30,
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 30,
            },
            CardEffect::OnPlayGain {
                good: Good::Food,
                amount: 20,
            },
        ],
        post_play: PostPlayDestination::PlayedArea,
    }
}

fn a090_organic_set() -> CardSet {
    let mut set = card_set_for_game(2, true);
    if set.definition("A090").is_none() {
        set.definitions.push(a090_definition());
    }
    set.definitions.push(setup_occupation());
    set
}

fn a090_organic_hands(set: &CardSet, with_d091: bool) -> Vec<Vec<String>> {
    let mut hands: Vec<Vec<String>> =
        vec![vec!["A090".to_string(), SETUP_ID.to_string()], Vec::new()];
    if with_d091 {
        assert!(set.definition("D091").is_some());
        hands[0].push("D091".to_owned());
    }
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut remaining = set.definitions.iter().filter(|card| {
            card.kind == kind
                && card.id != "A090"
                && card.id != SETUP_ID
                && (!with_d091 || card.id != "D091")
        });
        for hand in hands.iter_mut() {
            let already = hand
                .iter()
                .filter(|id| set.definition(id).is_some_and(|card| card.kind == kind))
                .count();
            for _ in already..7 {
                hand.push(
                    remaining
                        .next()
                        .expect("enough cards to deal seven of each kind")
                        .id
                        .clone(),
                );
            }
        }
    }
    hands
}

fn idle_space(game: &Game) -> Space {
    let legal = game.legal_spaces();
    [
        Space::DayLaborer,
        Space::Fishing,
        Space::GrainSeeds,
        Space::ClayPit,
        Space::ReedBank,
        Space::Forest,
        Space::Copse,
        Space::Grove,
        Space::Hollow,
        Space::WesternQuarry,
        Space::EasternQuarry,
    ]
    .into_iter()
    .find(|space| legal.contains(space))
    .expect("an idle action space is available")
}

fn is_a090_round_space_offer(pending: &crate::pending::PendingDecision) -> bool {
    matches!(
        &pending.kind,
        PendingKind::RoundSpace { entries, .. }
            if entries.len() == 1 && entries[0].card_id == "A090"
    )
}

/// Organic game reaching a stone-house round start through real actions and
/// recorded events: seat 0 plays the resource-granting setup occupation and
/// A090 at Lessons, then renovates wood -> clay -> stone on the real House
/// Redevelopment space once it is revealed (stage 2, rounds 5-7). The
/// returned game is paused on A090's next round-start offer, so its save
/// replays through `Game::load_json`.
fn a090_organic_stone_house_pending() -> Game {
    let set = a090_organic_set();
    let hands = a090_organic_hands(&set, false);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("organic A090 game setup");
    let renovate = Detail::Renovate {
        bonus_improvement: None,
        instant_bake: 0,
        pastures: Vec::new(),
    };
    let mut stage = 0;
    for _ in 0..64 {
        if let Some(pending) = game.pending() {
            if is_a090_round_space_offer(pending) {
                assert_eq!(pending.player, 0);
                assert!(game.public.round >= 7);
                assert_eq!(game.public.players[0].house, House::Stone);
                return game;
            }
            let default = pending
                .headless_default_resolution()
                .expect("non-A090 pending has a headless default");
            game.resolve_pending_and_resume(default)
                .expect("drain non-A090 pending");
            continue;
        }
        let round = game.public.round;
        let active = game.public.active_player;
        let can_renovate = game.legal_spaces().contains(&Space::HouseRedevelopment);
        let action = if active == 0 && stage == 0 && round == 1 {
            stage = 1;
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: SETUP_ID.to_owned(),
                },
            }
        } else if active == 0 && stage == 1 && round >= 2 {
            stage = 2;
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: "A090".to_owned(),
                },
            }
        } else if active == 0 && stage == 2 && can_renovate {
            assert_eq!(game.public.players[0].house, House::Wood);
            stage = 3;
            Action {
                space: Space::HouseRedevelopment,
                detail: renovate.clone(),
            }
        } else if active == 0 && stage == 3 && can_renovate {
            assert_eq!(game.public.players[0].house, House::Clay);
            stage = 4;
            Action {
                space: Space::HouseRedevelopment,
                detail: renovate.clone(),
            }
        } else {
            Action {
                space: idle_space(&game),
                detail: Detail::None,
            }
        };
        let transition = game
            .apply_with_decisions(action)
            .expect("organic A090 action is legal");
        if let Transition::Paused(pending) = &transition {
            if is_a090_round_space_offer(pending) {
                assert_eq!(pending.player, 0);
                assert!(game.public.round >= 7);
                assert_eq!(game.public.players[0].house, House::Stone);
                return game;
            }
        }
    }
    panic!("organic A090 game did not reach the stone-house round-start offer");
}

fn legal_a090_cells(player: &crate::model::Player, food_cost: u32) -> Vec<usize> {
    (0..crate::model::FARM_CELLS)
        .filter(|&cell| {
            let mut preview = player.clone();
            preview.supply.pay(Good::Food, food_cost).is_ok()
                && crate::engine::plow_at(&mut preview, cell, true).is_ok()
        })
        .collect()
}

fn resolve_cell(game: &mut Game, entry: usize, detail: Option<Detail>) -> Result<(), String> {
    game.resolve_pending_and_resume(PendingResolution::RoundSpace { entry, detail })
        .map(|_| ())
}

#[test]
fn a090_stone_house_round_start_offers_paid_plow_and_accepts_chosen_cell() {
    let mut game = a090_game(0, House::Stone, 2);
    game.start_round().expect("advance to round 2");
    let pending = game.pending().expect("A090 offer queued at round start");
    assert_eq!(pending.player, 0);
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        panic!("A090 offer must be a round-space owner choice");
    };
    assert_eq!(*round, 2);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "A090");
    assert_eq!(
        entries[0].action,
        Some(crate::model::RoundSpaceAction::Plow { food_cost: 1 })
    );
    assert!(matches!(
        entries[0].payload,
        crate::model::RoundSpacePayload::FieldTile
    ));

    let cells = legal_a090_cells(&game.public.players[0], 1);
    assert!(
        !cells.is_empty(),
        "stone house + food must expose a legal cell"
    );
    let chosen = cells[0];
    let other_before = game.public.players[1].clone();
    resolve_cell(&mut game, 0, Some(Detail::Plow { cell: chosen }))
        .expect("chosen legal cell accepted");

    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, 1, "exactly 1 food paid");
    assert_eq!(owner.fields(), 1, "exactly 1 field added");
    assert!(matches!(owner.farm[chosen].tile, Tile::Field { .. }));
    assert_eq!(game.public.players[1].supply, other_before.supply);
    assert_eq!(game.public.players[1].fields(), other_before.fields());
    assert!(game.pending().is_none(), "offer consumed once");
    assert!(
        !owner.round_space_deliveries.contains_key(&2),
        "no same-round duplicate offer remains"
    );

    // The next round start offers again (recurring every round).
    game.start_round().expect("advance to round 3");
    let pending = game.pending().expect("A090 re-offered at round 3");
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        panic!("round-space offer");
    };
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "A090");

    // Declining pays nothing and plows nothing, and consumes the offer.
    resolve_cell(&mut game, 0, None).expect("decline accepted");
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.food, 1, "decline pays no food");
    assert_eq!(owner.fields(), 1, "decline plows no field");
    assert!(game.pending().is_none());
    assert!(!owner.round_space_deliveries.contains_key(&3));

    // The round after a decline also offers again.
    game.start_round().expect("advance to round 4");
    let pending = game
        .pending()
        .expect("A090 offers again after a declined round");
    let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
        panic!("round-space offer");
    };
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "A090");
}

#[test]
fn a090_wood_and_clay_houses_never_offer() {
    for house in [House::Wood, House::Clay] {
        let mut game = a090_game(0, house, 2);
        for round in 2..=4 {
            game.start_round()
                .unwrap_or_else(|e| panic!("advance to round {round}: {e}"));
            assert!(
                game.pending().is_none(),
                "{house:?} house round {round} must not offer A090"
            );
            assert_eq!(game.public.players[0].supply.food, 2);
            assert_eq!(game.public.players[0].fields(), 0);
            assert!(game.public.players[0].round_space_deliveries.is_empty());
        }
    }
}

#[test]
fn a090_stone_house_without_food_offers_nothing() {
    let mut game = a090_game(0, House::Stone, 0);
    game.start_round().expect("advance to round 2");
    assert!(game.pending().is_none(), "no food, no offer");
    assert_eq!(game.public.players[0].supply.food, 0);
    assert_eq!(game.public.players[0].fields(), 0);
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

#[test]
fn a090_stone_house_without_legal_empty_field_offers_nothing() {
    let mut game = a090_game(0, House::Stone, 2);
    for cell in &mut game.public.players[0].farm {
        cell.tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        cell.stable = false;
    }
    game.start_round().expect("advance to round 2");
    assert!(
        game.pending().is_none(),
        "a full farm with no legal cell must not offer A090"
    );
    assert_eq!(game.public.players[0].supply.food, 2);
    assert!(game.public.players[0].round_space_deliveries.is_empty());
}

#[test]
fn a090_only_the_owner_is_offered_and_charged() {
    let mut game = a090_game(1, House::Stone, 2);
    game.start_round().expect("advance to round 2");
    let pending = game.pending().expect("owner offer queued");
    assert_eq!(pending.player, 1);
    let cells = legal_a090_cells(&game.public.players[1], 1);
    let chosen = cells[0];
    let seat0_food = game.public.players[0].supply.food;
    let seat0_fields = game.public.players[0].fields();
    resolve_cell(&mut game, 0, Some(Detail::Plow { cell: chosen })).expect("owner accepts");
    assert_eq!(game.public.players[1].supply.food, 1);
    assert_eq!(game.public.players[1].fields(), 1);
    assert_eq!(game.public.players[0].supply.food, seat0_food);
    assert_eq!(game.public.players[0].fields(), seat0_fields);
}

#[test]
fn a090_headless_default_declines_without_paying_or_plowing() {
    let mut game = a090_game(0, House::Stone, 2);
    game.start_round().expect("advance to round 2");
    let pending = game.pending().expect("A090 offer queued");
    let default = pending
        .headless_default_resolution()
        .expect("headless default resolution");
    let expected = PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    };
    assert_eq!(
        default, expected,
        "the optional paid plow defaults to decline"
    );
    game.resolve_pending_and_resume(default)
        .expect("default declines cleanly");
    assert_eq!(game.public.players[0].supply.food, 2);
    assert_eq!(game.public.players[0].fields(), 0);
    assert!(game.pending().is_none());
}

#[test]
fn a090_organic_stone_house_offer_replays_through_canonical_load_json() {
    let game = a090_organic_stone_house_pending();
    let pending = game.pending().expect("A090 offer queued at round start");
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        panic!("A090 offer must be a round-space owner choice");
    };
    assert!(*round >= 7);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "A090");

    // Canonical save -> load replays the recorded event log and keeps the
    // pending offer and state hash identical.
    let saved = game.save_json().expect("save the paused offer");
    let mut loaded = Game::load_json(&saved).expect("canonical replay keeps the paused offer");
    assert_eq!(loaded.public, game.public);
    assert_eq!(loaded.state_hash(), game.state_hash());
    assert_eq!(
        loaded.pending().map(|pending| &pending.kind),
        game.pending().map(|pending| &pending.kind)
    );

    let cells = legal_a090_cells(&loaded.public.players[0], 1);
    let chosen = cells[0];
    let food_before = loaded.public.players[0].supply.food;
    let other_before = loaded.public.players[1].clone();
    resolve_cell(&mut loaded, 0, Some(Detail::Plow { cell: chosen }))
        .expect("canonical replay accepts the chosen cell");
    assert_eq!(loaded.public.players[0].supply.food, food_before - 1);
    assert_eq!(loaded.public.players[0].fields(), 1);
    assert!(matches!(
        loaded.public.players[0].farm[chosen].tile,
        Tile::Field { .. }
    ));
    assert_eq!(loaded.public.players[1].supply, other_before.supply);
    assert_eq!(loaded.public.players[1].fields(), other_before.fields());
    assert!(loaded.pending().is_none());

    // The resolved state also replays through the canonical save path.
    let accepted = loaded.save_json().expect("save the accepted offer");
    let replayed = Game::load_json(&accepted).expect("resolved state replays");
    assert_eq!(replayed.public, loaded.public);
    assert_eq!(replayed.state_hash(), loaded.state_hash());
}

#[test]
fn a090_web_session_presents_human_choice_rejects_invalid_answers_and_roundtrips() {
    use crate::web::Session;
    use serde_json::json;

    let game = a090_organic_stone_house_pending();
    let mut session = Session::new(game.config.clone()).expect("session");
    let mut wrapper = session.export_save().expect("session save");
    wrapper["game"] = serde_json::from_str(&game.save_json().expect("game save")).expect("json");
    session.import_save(&wrapper).expect("import");

    let offer = session.view()["decision"].clone();
    assert_eq!(offer["type"], "d091_plow");
    assert_eq!(offer["source_card"], "A090");
    assert_eq!(offer["card_name"], "鋤職人");
    assert_eq!(offer["cost"], 1);
    let cells: Vec<usize> = offer["cells"]
        .as_array()
        .expect("cells")
        .iter()
        .map(|value| value.as_u64().expect("cell") as usize)
        .collect();
    let expected_cells = legal_a090_cells(&game.public.players[0], 1);
    assert_eq!(
        cells, expected_cells,
        "view lists exactly the engine-legal cells"
    );
    assert!(!cells.is_empty());
    let decision_id = offer["decision_id"].clone();
    let before = session.export_save().expect("before");
    let chosen = cells[0];
    let invalid_cell = (0..crate::model::FARM_CELLS)
        .find(|cell| !cells.contains(cell))
        .expect("at least one illegal cell");

    for bad in [
        json!({"decision_id": decision_id.as_u64().unwrap() + 1, "d091_cell": chosen}),
        json!({"decision_id": decision_id, "d091_cell": invalid_cell}),
        json!({"decision_id": decision_id, "d091_cell": 99}),
        json!({"decision_id": decision_id}),
        json!({"decision_id": decision_id, "d091_cell": "not-a-cell"}),
    ] {
        assert!(
            session.resolve_decision(&bad).is_err(),
            "invalid answer must be rejected: {bad}"
        );
        assert_eq!(
            session.export_save().expect("unchanged"),
            before,
            "rejected answer leaves the session unchanged"
        );
    }

    // Saved pending state reloads with the same offer.
    let mut reloaded = Session::new(game.config.clone()).expect("reloaded session");
    reloaded.import_save(&before).expect("reload");
    assert_eq!(reloaded.view()["decision"], offer);

    // Accept the chosen cell.
    session
        .resolve_decision(&json!({"decision_id": decision_id, "d091_cell": chosen}))
        .expect("accept");
    let saved = session.export_save().expect("saved after accept");
    let loaded = Game::load_json(&saved["game"].to_string()).expect("loaded game");
    let owner = &loaded.public.players[0];
    assert_eq!(owner.supply.food, game.public.players[0].supply.food - 1);
    assert_eq!(owner.fields(), 1);
    assert!(matches!(owner.farm[chosen].tile, Tile::Field { .. }));
    assert!(loaded.pending().is_none());
    // A second answer to the consumed decision is rejected without change.
    assert!(session
        .resolve_decision(&json!({"decision_id": decision_id, "d091_cell": chosen}))
        .is_err());
    assert_eq!(session.export_save().expect("unchanged"), saved);

    // Decline on the same reloaded offer pays nothing and plows nothing.
    reloaded
        .resolve_decision(&json!({"decision_id": decision_id, "d091_cell": null}))
        .expect("decline");
    let declined = reloaded.export_save().expect("declined save");
    let loaded = Game::load_json(&declined["game"].to_string()).expect("declined game");
    let owner = &loaded.public.players[0];
    assert_eq!(owner.supply.food, game.public.players[0].supply.food);
    assert_eq!(owner.fields(), 0);
    assert!(loaded.pending().is_none());
}

/// Starting from a genuine controlled hand, play D091 on R3 (reservations in
/// R7/10/13) and renovate legally to stone. Earlier single-card offers are
/// resolved normally with their headless declines until both actual entries
/// are grouped into the same RoundSpace decision.
fn a090_d091_organic_joint_pending() -> Game {
    let set = a090_organic_set();
    let hands = a090_organic_hands(&set, true);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let renovate = Detail::Renovate {
        bonus_improvement: None,
        instant_bake: 0,
        pastures: Vec::new(),
    };
    let mut stage = 0;
    for _ in 0..120 {
        if let Some(pending) = game.pending() {
            if matches!(&pending.kind, PendingKind::RoundSpace { entries, .. }
                if entries.iter().any(|entry| entry.card_id == "A090")
                    && entries.iter().any(|entry| entry.card_id == "D091"))
            {
                assert_eq!(pending.player, 0);
                assert_eq!(game.public.players[0].house, House::Stone);
                assert!([7, 10, 13].contains(&game.public.round));
                return game;
            }
            let answer = pending
                .headless_default_resolution()
                .expect("ordinary earlier offer default");
            game.resolve_pending_and_resume(answer).unwrap();
            continue;
        }
        let active = game.public.active_player;
        let legal = game.legal_spaces();
        let mut action = None;
        if active == 0 {
            let occupation = match stage {
                0 => Some(SETUP_ID),
                1 if game.public.round >= 2 => Some("A090"),
                2 if game.public.round >= 3 => Some("D091"),
                _ => None,
            };
            if let Some(id) = occupation {
                if legal.contains(&Space::Lessons) {
                    action = Some(Action {
                        space: Space::Lessons,
                        detail: Detail::PlayOccupation {
                            card_id: id.to_owned(),
                        },
                    });
                    stage += 1;
                }
            } else if (stage == 3 || stage == 4) && legal.contains(&Space::HouseRedevelopment) {
                assert_eq!(
                    game.public.players[0].house,
                    if stage == 3 { House::Wood } else { House::Clay }
                );
                action = Some(Action {
                    space: Space::HouseRedevelopment,
                    detail: renovate.clone(),
                });
                stage += 1;
            }
        }
        let action = action.unwrap_or_else(|| Action {
            space: idle_space(&game),
            detail: Detail::None,
        });
        game.apply_with_decisions(action)
            .expect("joint fixture uses only ordinary legal actions");
    }
    panic!("did not reach a real joint A090/D091 round-start decision");
}

#[test]
fn a090_d091_joint_web_paid_plow_routes_the_presented_entry_and_replays() {
    use crate::web::Session;
    use serde_json::json;

    let game = a090_d091_organic_joint_pending();
    let mut initial = Session::new(game.config.clone()).unwrap();
    let mut wrapper = initial.export_save().unwrap();
    wrapper["game"] = serde_json::from_str(&game.save_json().unwrap()).unwrap();
    initial.import_save(&wrapper).unwrap();
    let initial_save = initial.export_save().unwrap();
    let first = initial.view()["decision"].clone();
    assert_eq!(first["type"], "d091_plow");
    assert!(
        first["source_card"].is_null(),
        "D091 retains display precedence"
    );
    assert_eq!(first["cost"], 1);
    let first_cell = first["cells"][0].as_u64().unwrap();
    let food = game.public.players[0].supply.food;
    let fields = game.public.players[0].fields();
    let other = game.public.players[1].clone();

    for accept_d091 in [false, true] {
        for accept_a090 in [false, true] {
            let mut session = Session::new(game.config.clone()).unwrap();
            session.import_save(&initial_save).unwrap();
            assert_eq!(session.view()["decision"], first);
            let answer = if accept_d091 {
                json!(first_cell)
            } else {
                serde_json::Value::Null
            };
            session
                .resolve_decision(&json!({"decision_id":first["decision_id"], "d091_cell":answer}))
                .unwrap();
            let mid_save = session.export_save().unwrap();
            let mid = Game::load_json(&mid_save["game"].to_string()).unwrap();
            let pending = mid
                .pending()
                .expect("A090 must remain after answering D091");
            let PendingKind::RoundSpace { entries, .. } = &pending.kind else {
                panic!("expected the remaining A090 reservation");
            };
            assert_eq!(entries.len(), 1);
            assert_eq!(
                entries[0].card_id, "A090",
                "the displayed D091 alone was consumed"
            );
            assert_eq!(
                mid.public.players[0].supply.food,
                food - u32::from(accept_d091)
            );
            assert_eq!(
                mid.public.players[0].fields(),
                fields + usize::from(accept_d091)
            );
            if accept_d091 {
                assert!(matches!(
                    mid.public.players[0].farm[first_cell as usize].tile,
                    Tile::Field { .. }
                ));
            }
            let second = session.view()["decision"].clone();
            assert_eq!(second["source_card"], "A090");
            assert_eq!(second["card_name"], "鋤職人");
            assert_eq!(second["cost"], 1);
            let second_cell = second["cells"][0].as_u64().unwrap();
            if accept_d091 {
                assert_ne!(
                    first_cell, second_cell,
                    "already plowed field cannot be picked again"
                );
            }
            let mut restored = Session::new(game.config.clone()).unwrap();
            restored.import_save(&mid_save).unwrap();
            assert_eq!(restored.view()["decision"], second);
            assert!(restored
                .resolve_decision(&json!({"decision_id":second["decision_id"], "d091_cell":99}))
                .is_err());
            assert_eq!(restored.export_save().unwrap(), mid_save);
            let answer = if accept_a090 {
                json!(second_cell)
            } else {
                serde_json::Value::Null
            };
            restored
                .resolve_decision(&json!({"decision_id":second["decision_id"], "d091_cell":answer}))
                .unwrap();
            let final_save = restored.export_save().unwrap();
            let final_game = Game::load_json(&final_save["game"].to_string()).unwrap();
            assert!(final_game.pending().is_none());
            assert_eq!(
                final_game.public.players[0].supply.food,
                food - u32::from(accept_d091) - u32::from(accept_a090)
            );
            assert_eq!(
                final_game.public.players[0].fields(),
                fields + usize::from(accept_d091) + usize::from(accept_a090)
            );
            if accept_a090 {
                assert!(matches!(
                    final_game.public.players[0].farm[second_cell as usize].tile,
                    Tile::Field { .. }
                ));
            }
            assert_eq!(final_game.public.players[1].supply, other.supply);
            assert_eq!(final_game.public.players[1].fields(), other.fields());
            assert!(!final_game.public.players[0]
                .round_space_deliveries
                .contains_key(&game.public.round));
            let mut reloaded = Session::new(game.config.clone()).unwrap();
            reloaded.import_save(&final_save).unwrap();
            assert_eq!(reloaded.export_save().unwrap(), final_save);
            assert_eq!(reloaded.view()["decision"], restored.view()["decision"]);
        }
    }
}
