//! A095 釣り師 (Angler) scenario tests for the gaps left by
//! `tests/a095_angler.rs` (`tests/` is a protected path in this change).
//!
//! That dedicated suite already pins the definition, the 0/1/2-vs-3 trigger
//! boundary, the pre-placement snapshot, the Fishing-only and owner-only
//! gates, the missing-snapshot fail-closed rule, the no-candidate resolution,
//! the mandatory (non-declinable) grant, a market-major purchase paying its
//! shown clay cost, and save/load around the paused decision. Its granted
//! hand minor is free, though, so two behaviours were not asserted
//! end-to-end: paying a cost-bearing hand minor through the granted action,
//! and the Fishing food already being collected when the granted-action
//! decision pauses (payment happens only on resolution). The unaffordable
//! hand minor case is covered here at engine level as well: with clay for a
//! major but no wood, majors are offered and no hand minor is.

use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet, PostPlayDestination};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space};
use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

/// The cost-bearing hand minor of this suite (wood 2, unlike the free minor
/// used by `tests/a095_angler.rs`).
const COST_MINOR: &str = "A095COSTMINOR";

/// The real A095 definition from the band-A catalog.
fn a095() -> CardDefinition {
    verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A095")
        .expect("A095 must be defined in verified_band_a_cards")
}

/// A filler card, so a set can satisfy `CardSet::validate`'s
/// seven-cards-per-kind-per-player floor without inventing a second real
/// card. Filler minors cost 1 wood, so a player with no wood is never
/// offered one for the granted action.
fn filler_card(kind: CardKind, index: usize) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: format!("A095_FILLER_{}_{}", kind as u8, index),
        kind,
        cost: match kind {
            CardKind::Occupation => vec![],
            CardKind::MinorImprovement => vec![(Good::Wood, 1)],
            // Fillers are only built for the two deck kinds; MultiType cards
            // carry no goods cost (D025 prints cost 0).
            CardKind::MultiType => vec![],
        },
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// A095 plus the wood-2 minor plus filler, up to the two-seat floor.
fn game_set() -> CardSet {
    let mut definitions = vec![a095()];
    definitions.push(CardDefinition {
        use_limit: None,
        id: COST_MINOR.to_string(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Wood, 2)],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });
    definitions
        .push(crate::cards::card_definition("E064").expect("the real E064 minor oven definition"));
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        for index in 0..13 {
            definitions.push(filler_card(kind, index));
        }
    }
    let set = CardSet { definitions };
    set.validate(2)
        .expect("the A095 scenario set must be valid");
    set
}

/// Starting hands over [`game_set`]: A095 and the cost minor in seat 0.
fn game_hands() -> Vec<Vec<String>> {
    let occupations = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::Occupation, index).id)
            .collect()
    };
    let minors = |range: std::ops::Range<usize>| -> Vec<String> {
        range
            .map(|index| filler_card(CardKind::MinorImprovement, index).id)
            .collect()
    };

    let mut seat0 = vec!["A095".to_string()];
    seat0.extend(occupations(0..6));
    seat0.push(COST_MINOR.to_string());
    seat0.extend(minors(0..6));
    assert_eq!(seat0.len(), 14, "seat 0 deals seven of each kind");

    let mut seat1 = occupations(6..13);
    seat1.extend(minors(6..13));
    assert_eq!(seat1.len(), 14, "seat 1 deals seven of each kind");
    vec![seat0, seat1]
}

/// A real 2-player game with A095 already played by seat 0 at Lessons. The
/// hook may adjust seat 0's supply after the play (the granted-action
/// selection tests need a specific purse).
fn game_with_a095_played_with(setup: impl FnOnce(&mut Game)) -> Game {
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        game_set(),
        game_hands(),
        0,
    )
    .expect("the A095 scenario game must set up");
    assert_eq!(game.public.active_player, 0, "seat 0 must start");
    assert_eq!(game.public.round, 1, "round 1 has the 1-food Fishing pile");
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing).copied(),
        Some(1),
        "round-1 Fishing holds exactly 1 food (at most 2 -> the effect fires)"
    );

    // Lessons is free with no occupation played yet, and A095 has no cost.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".to_string(),
        },
    })
    .expect("A095 must be playable at Lessons");
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "A095"),
        "A095 entered the played area"
    );
    assert!(
        game.pending.is_none(),
        "playing A095 itself raises no decision"
    );
    setup(&mut game);
    game
}

/// Seat 1's filler placement, so seat 0 is active again for Fishing. Grain
/// Seeds pays no food, so the Fishing pile is unambiguous.
fn opponent_places(game: &mut Game) {
    assert_eq!(game.public.active_player, 1);
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .expect("Grain Seeds must be legal for seat 1");
    assert_eq!(game.public.active_player, 0);
    assert_eq!(
        game.public.accumulations.get(&Space::Fishing).copied(),
        Some(1),
        "Fishing still stands at 1 food once seat 0 is active again"
    );
}

/// Seat 0's second worker on Fishing: must pause on the granted action.
fn seat0_takes_fishing_paused(game: &mut Game) {
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("the Fishing placement must be legal");
    let Transition::Paused(pending) = transition else {
        panic!("A095 must pause on its granted improvement action: {transition:?}");
    };
    assert_eq!(pending.player, 0, "the owner decides");
}

/// Whether `option` is the hand minor `card_id`.
fn is_hand_minor(option: &MajorOrMinorOption, card_id: &str) -> bool {
    matches!(
        option,
        MajorOrMinorOption::Minor { card_id: offered, .. } if offered.as_str() == card_id
    )
}

/// The offered options of the pending A095 decision.
fn pending_options(game: &Game) -> &[MajorOrMinorOption] {
    match &game
        .pending
        .as_ref()
        .expect("a decision must be pending")
        .kind
    {
        PendingKind::MajorOrMinorImprovementAction {
            source_card,
            options,
            trigger_space,
            ..
        } => {
            assert_eq!(source_card, "A095");
            assert_eq!(*trigger_space, Space::Fishing);
            options
        }
        other => panic!("expected the A095 decision, got {other:?}"),
    }
}

/// The granted action plays a cost-bearing hand minor and pays exactly its
/// printed cost. Timing: the Fishing food from the ordinary space action is
/// already collected when the decision pauses, while the minor's cost is
/// paid only when the decision resolves.
#[test]
fn a095_granted_action_pays_the_hand_minors_cost_after_collecting_fishing_food() {
    let mut game = game_with_a095_played_with(|game| {
        game.public.players[0].supply.wood = 5;
    });
    opponent_places(&mut game);
    let food_before = game.public.players[0].supply.food;

    seat0_takes_fishing_paused(&mut game);

    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "the 1-food Fishing pile is collected before the granted-action decision"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 5,
        "no cost is paid while the decision is still pending"
    );
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, COST_MINOR))
        .expect("the wood-2 hand minor must be offered");
    let offered_cost = match &pending_options(&game)[position] {
        MajorOrMinorOption::Minor { cost, .. } => cost.clone(),
        other => panic!("position must name a minor, got {other:?}"),
    };
    assert_eq!(
        offered_cost.get(&Good::Wood).copied(),
        Some(2),
        "the offered minor carries its printed wood-2 cost"
    );

    let transition = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("resolving the granted action must succeed");
    assert_eq!(transition, Transition::Completed);
    assert!(game.pending.is_none(), "the decision is consumed");
    assert_eq!(
        game.public.players[0].supply.wood, 3,
        "resolving pays exactly the minor's printed wood 2 (5 -> 3)"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == COST_MINOR),
        "the chosen minor must move to the played area"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == COST_MINOR),
        "the chosen minor must leave the hand"
    );
    assert!(
        game.public.used.contains(&Space::Fishing),
        "the underlying placement still completes"
    );
    game.validate().expect("the resolved game must stay valid");
}

/// Cost gate on the offered candidates: with clay enough for a market major
/// but no wood, the granted action offers a major and no hand minor (the
/// wood-2 scenario minor and every wood-1 filler minor are unpayable).
#[test]
fn a095_granted_action_skips_an_unaffordable_hand_minor_but_offers_majors() {
    let mut game = game_with_a095_played_with(|game| {
        game.public.players[0].supply.wood = 0;
        game.public.players[0].supply.clay = 10;
    });
    opponent_places(&mut game);
    seat0_takes_fishing_paused(&mut game);

    let options = pending_options(&game);
    assert!(
        options
            .iter()
            .any(|option| matches!(option, MajorOrMinorOption::Major { .. })),
        "a payable market major must be offered: {options:?}"
    );
    assert!(
        !options
            .iter()
            .any(|option| matches!(option, MajorOrMinorOption::Minor { .. })),
        "no unpayable hand minor may be offered: {options:?}"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "offering candidates pays nothing"
    );
}

#[test]
fn a095_granted_paper_knife_keeps_the_real_purchase_and_pauses_before_worker_commit() {
    let mut set = game_set();
    let knife = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A003")
        .unwrap();
    let knife_position = set
        .definitions
        .iter()
        .position(|card| card.id == COST_MINOR)
        .unwrap();
    set.definitions[knife_position] = knife;
    let mut hands = game_hands();
    hands[0][7] = "A003".into();
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    for (space, detail) in [
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "A095".into(),
            },
        ),
        (Space::GrainSeeds, Detail::None),
        (Space::Forest, Detail::None),
        (Space::ClayPit, Detail::None),
    ] {
        game.apply(Action { space, detail }).unwrap();
    }
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.active_player, 0);
    let wood = game.public.players[0].supply.wood;
    let food = game.public.players[0].supply.food;
    let fishing = game.public.accumulations[&Space::Fishing];
    assert_eq!(fishing, 2);
    seat0_takes_fishing_paused(&mut game);
    let parent = game.pending().unwrap().clone();
    let index = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, "A003"))
        .expect("the real minor can be purchased through Angler");
    let Transition::Paused(select) = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(index),
        })
        .unwrap()
    else {
        panic!("the paid minor must wait for the owner's actual trio");
    };
    assert_ne!(select.id, parent.id);
    assert_eq!(select.continuation, parent.continuation);
    assert_eq!(game.public.players[0].supply.wood, wood - 1);
    assert_eq!(game.public.players[0].supply.food, food + fishing);
    assert!(!game.public.used.contains(&Space::Fishing));
    assert_eq!(game.public.workers_placed[0], 0);
    game = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(game.pending(), Some(select.as_ref()));
    let selected = hands[0][1..4].to_vec();
    game.resolve_pending_and_resume(PendingResolution::Custom {
        payload: serde_json::json!({"answer":"select","cards":selected}),
    })
    .unwrap();
    let offer = crate::paper_knife::web_offer(game.pending().unwrap()).unwrap();
    let drawn = offer["card"].as_str().unwrap();
    assert!(selected.iter().any(|card| card == drawn));
    let save = game.save_json().unwrap();
    for play in [false, true] {
        let mut branch = Game::load_json(&save).unwrap();
        assert_eq!(
            crate::paper_knife::web_offer(branch.pending().unwrap()).unwrap(),
            offer,
        );
        assert_eq!(
            branch
                .resolve_pending_and_resume(PendingResolution::Custom {
                    payload: serde_json::json!({"answer":"play","play":play}),
                })
                .unwrap(),
            Transition::Completed
        );
        assert!(branch.public.used.contains(&Space::Fishing));
        assert_eq!(branch.public.workers_placed[0], 1);
        assert_eq!(branch.public.players[0].supply.wood, wood - 1);
        assert_eq!(branch.public.players[0].supply.food, food + fishing);
        assert!(branch.cards.hands[1].iter().any(|card| card == "A003"));
        assert_eq!(
            branch.public.players[0]
                .played_cards
                .iter()
                .any(|card| card == drawn),
            play
        );
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.public);
        assert_eq!(replay.cards.hands, branch.cards.hands);
    }
}

/// A minor oven obtained through the A095 granted action opens its printed
/// on-play Bake Bread offer, and that offer survives a save/replay round trip.
#[test]
fn a095_granted_minor_oven_opens_the_on_play_bake() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let mut game = game_with_a095_played_with(|game| {
        game.public.players[0].supply.clay = 2;
        game.public.players[0].supply.grain = 1;
        game.cards.hands[0].push("E064".to_string());
    });
    opponent_places(&mut game);
    seat0_takes_fishing_paused(&mut game);
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, "E064"))
        .expect("the E064 hand minor must be offered by the A095 grant");
    let transition = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("resolving the granted action must succeed");
    let Transition::Paused(pending) = transition else {
        panic!("E064 must open its on-play bake offer: {transition:?}");
    };
    assert_eq!(pending.context["minor_oven_on_play"], true);
    assert_eq!(pending.player, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E064"));
    assert_eq!(
        game.public.players[0].supply.clay, 0,
        "E064 paid its printed clay cost"
    );

    // The purse and the hand are rigged after setup, so `Game::load_json`'s
    // organic event replay cannot reconstruct this fixture; the canonical save
    // path still preserves the paused on-play offer.
    let paused = game.save_json().unwrap();
    let mut replay = serde_json::from_str::<Game>(&paused).unwrap();
    let food_before = replay.public.players[0].supply.food;
    let grain_before = replay.public.players[0].supply.grain;
    replay
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
                    grain: 1,
                }],
            }),
        })
        .expect("the on-play bake must resolve on the replayed state");
    assert_eq!(replay.public.players[0].supply.food, food_before + 3);
    assert_eq!(replay.public.players[0].supply.grain, grain_before - 1);
    assert!(replay.pending.is_none());
}

/// Organic fixture for Issue #4152: E064 is dealt in seat 0's initial hand,
/// clay and grain come from real board placements, and the granted improvement
/// action buys the real minor oven. The typed on-play bake pause then survives
/// a real `Game::load_json` save/replay of the organic event log.
fn organic_hands() -> Vec<Vec<String>> {
    let set = game_set();
    let mut hands: Vec<Vec<String>> =
        vec![vec!["A095".to_string(), "E064".to_string()], Vec::new()];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut remaining = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "A095" && card.id != "E064");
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

#[test]
fn a095_organic_granted_minor_oven_replays_through_load_json() {
    use crate::baking_capability::{BakingSource, BakingSourceAllocation, MinorBakingSlot};
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        game_set(),
        organic_hands(),
        0,
    )
    .expect("the organic A095 game must set up");
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A095".to_string(),
        },
    })
    .expect("A095 must be playable at Lessons");
    game.apply(Action {
        space: Space::Forest,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 2, "round 1 ends after four placements");
    game.apply(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    game.apply(Action {
        space: Space::GrainSeeds,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].supply.clay, 2,
        "the Clay Pit supplied E064's printed cost"
    );
    let transition = game
        .apply_with_decisions(Action {
            space: Space::Fishing,
            detail: Detail::None,
        })
        .expect("the second-round Fishing placement is legal");
    let Transition::Paused(_) = transition else {
        panic!("A095 must pause on its granted improvement action: {transition:?}");
    };
    let position = pending_options(&game)
        .iter()
        .position(|option| is_hand_minor(option, "E064"))
        .expect("the dealt E064 must be offered by the A095 grant");
    let transition = game
        .resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(position),
        })
        .expect("resolving the granted action must succeed");
    let Transition::Paused(pending) = transition else {
        panic!("E064 must open its on-play bake offer: {transition:?}");
    };
    assert_eq!(pending.context["minor_oven_on_play"], true);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "E064"));
    assert_eq!(
        game.public.players[0].supply.clay, 0,
        "E064 paid its printed clay cost"
    );
    assert_eq!(game.public.players[0].supply.grain, 1);

    let paused = game.save_json().expect("save the paused bake offer");
    let mut replay =
        Game::load_json(&paused).expect("the canonical replay keeps the organic pause");
    assert_eq!(replay.public, game.public);

    let mut forged = Game::load_json(&paused).expect("reload for the forged source");
    if let PendingKind::GrantedAction { source_card, .. } =
        &mut forged.pending_mut().expect("pending").kind
    {
        *source_card = "E063".to_string();
    }
    assert!(
        Game::load_json(&forged.save_json().unwrap()).is_err(),
        "a forged on-play source must not load"
    );

    let mut wrong_source = Game::load_json(&paused).expect("reload for the unowned slot");
    assert!(
        wrong_source
            .resolve_pending_and_resume(PendingResolution::GrantedAction {
                detail: Some(Detail::BakeWithSources {
                    baking: vec![BakingSourceAllocation {
                        source: BakingSource::Minor(MinorBakingSlot::IronOven),
                        grain: 1,
                    }],
                }),
            })
            .is_err(),
        "an unowned minor slot cannot bake"
    );

    let mut declined = Game::load_json(&paused).expect("reload for the decline");
    let food = declined.public.players[0].supply.food;
    let grain = declined.public.players[0].supply.grain;
    declined
        .resolve_pending_and_resume(PendingResolution::GrantedAction { detail: None })
        .expect("declining the printed optional bake must resolve");
    assert_eq!(declined.public.players[0].supply.food, food);
    assert_eq!(declined.public.players[0].supply.grain, grain);

    let food_before = replay.public.players[0].supply.food;
    let grain_before = replay.public.players[0].supply.grain;
    replay
        .resolve_pending_and_resume(PendingResolution::GrantedAction {
            detail: Some(Detail::BakeWithSources {
                baking: vec![BakingSourceAllocation {
                    source: BakingSource::Minor(MinorBakingSlot::SimpleOven),
                    grain: 1,
                }],
            }),
        })
        .expect("the on-play bake must resolve after the canonical load");
    assert_eq!(replay.public.players[0].supply.food, food_before + 3);
    assert_eq!(replay.public.players[0].supply.grain, grain_before - 1);
    assert!(replay.pending.is_none());
}
