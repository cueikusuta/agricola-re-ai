//! E146 転売人 (Reseller) scenario tests.
//!
//! Spec: data/bga-card-specs/E146.json (needs_resolution; frequency
//! once_per_game, optional). Contract: data/bga-card-tests/E146.json
//! (E146-play / E146-minor-gain / E146-decline / E146-once-per-game /
//! E146-major-buy / E146-hearth-exchange / E146-food-cost /
//! E146-grain-cost-no-trigger / E146-mixed-cost-partial /
//! E146-other-player-no-trigger). Printed text (BGA Agricola card wiki
//! E146, agricola.cloudfree.jp ?p=2607): 「このゲーム中1度だけ、進歩を出す
//! か建設した後すぐに、その進歩に記載されたコストを共通のストックから得
//! ことができる。」 English (compendium v4.1): "Once this game, immediately
//! after playing or building an improvement, you can choose to get its
//! printed cost from the general supply."
//!
//! Coverage:
//! - a minor improvement played from hand pauses on exactly one typed
//!   `PendingKind::AfterImprovementPrintedCostGain` whose gains equal the
//!   printed cost, and the one-shot `Game::apply` resolves it through
//!   `default_resolution` (accept): paid cost and gain cancel out, and the
//!   game-long use is consumed at offer time (E146-minor-gain)
//! - declining grants nothing but still spends the once-per-game use, so a
//!   later improvement never offers again (E146-decline, E146-once-per-game)
//! - a major purchase offers the purchased improvement's printed clay from
//!   the clay-construction scan (E146-major-buy), and the Fireplace→Cooking
//!   Hearth exchange offers the Hearth's5 clay even though the improvement
//!   list only swaps one card (E146-hearth-exchange)
//! - food cost components are part of the offer (B010 移動住宅 wood3+food3,
//!   E146-food-cost); grain-only costs withhold every component, so nothing
//!   fires and the use stays unconsumed (E146-grain-cost-no-trigger); a
//!   mixed stone+vegetable cost yields only the confirmed stone part
//!   (E146-mixed-cost-partial)
//! - another player's E146 never fires on this player's plays or builds
//!   (E146-other-player-no-trigger)
//!
//! Pause idiom (ch03/b060): `Game::apply` is one-shot, so the accept paths
//! run through it (exercising `default_resolution`), while the decline
//! path drives the public `card_events::dispatch_after_clay_construction`
//! directly, stamps `state_hash_before`, and resumes through
//! `Game::resolve_pending_and_resume`.

use super::harness::Scenario;
use agricola_re_ai::card_events::dispatch_after_clay_construction;
use agricola_re_ai::cards::CardDefinition;
use agricola_re_ai::engine::{Detail, PurchaseMode};
use agricola_re_ai::model::{Good, Improvement, Player, RoundCard, Space};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

/// The experimental2-player pool plus exactly the cards these cases need.
/// The full catalog is NOT a valid game set (`Game::with_cards` rejects
/// cards with no active effects at2 players, e.g. A135), and
/// `with_extra_cards` skips ids the pool already carries, so the extras
/// are idempotent.
fn e146_scenario() -> Scenario {
    const NEEDED: [&str; 6] = ["E146", "E018", "A015", "B010", "C059", "B008"];
    let mut extras: Vec<CardDefinition> = Vec::new();
    for def in agricola_re_ai::cards::verified_band_e_cards()
        .into_iter()
        .chain(agricola_re_ai::cards::verified_after_worker_space_cards())
        .chain(agricola_re_ai::cards::verified_extra_simple_cards())
        .chain(agricola_re_ai::cards::verified_band_c_cards())
        .chain(agricola_re_ai::cards::verified_b_onplay_simple_cards())
    {
        if NEEDED.contains(&def.id.as_str()) {
            extras.push(def);
        }
    }
    Scenario::with_extra_cards(2, extras)
}

/// Stamp the pending decision with the current state hash (the engine's
/// pause-commit step) so `resolve_pending_and_resume` accepts it.
fn stamp(scenario: &mut Scenario) {
    let hash = scenario.game.state_hash();
    if let Some(pending) = scenario.game.pending.as_mut() {
        pending.state_hash_before = hash;
    }
}

/// Run the clay-construction dispatch for player 0 against the scenario's
/// own game state, exactly as the engine's post-work chain does, leaving
/// any created decision in `game.pending` (un-stamped — stamp before
/// resolving). `previous` is the pre-action player snapshot.
fn dispatch_clay_on(
    scenario: &mut Scenario,
    previous: &Player,
    improvement: Improvement,
) -> Transition {
    let game = &mut scenario.game;
    dispatch_after_clay_construction(
        &game.card_set,
        0,
        previous,
        Some(improvement),
        &mut game.cards,
        &mut game.public.players,
        &mut game.public.improvement_market,
        &mut game.public.well_food_schedule,
        game.public.round,
        &game.public.used,
        &mut game.event_budget,
        &mut game.public.card_uses,
        &mut game.public.card_uses_game,
        &game.card_use_limits,
        &mut game.pending,
        true,
    )
    .expect("clay-construction dispatch must succeed")
}

/// E146-minor-gain: playing A015 大工の手斧 (printed cost: 1 wood) from
/// hand pauses on the typed offer; the one-shot apply resolves it with the
/// headless default (accept), so the paid wood and the printed-cost wood
/// cancel and the game-long use is consumed.
#[test]
fn e146_minor_gain() {
    let mut s = e146_scenario();
    s.set_round(3)
        .place_played_card(0, "E146")
        .give_hand_card(0, "A015");
    s.set_good(0, Good::Wood, 4);
    let wood_before = s.good(0, Good::Wood);

    s.play_minor("A015")
        .expect("A015 play must pause on the E146 offer and auto-accept");

    assert_eq!(
        s.good(0, Good::Wood),
        wood_before,
        "1 wood paid for A015 and 1 wood of printed cost gained from the general supply"
    );
    assert_eq!(
        s.game.public.card_uses_game.get("E146"),
        Some(&1),
        "the once-per-game use is consumed when the offer is created"
    );
    assert!(
        !s.game.has_pending(),
        "the default resolution consumed the decision"
    );
    assert!(
        s.player(0).played_cards.iter().any(|id| id == "A015"),
        "A015 stays in the play area"
    );
    s.game.validate().expect("game stays valid after the offer");
}

/// E146-decline: the owner may decline; nothing is gained, but the
/// once-per-game use was already spent when the offer was created, so a
/// later improvement never offers again.
#[test]
fn e146_decline() {
    let mut s = e146_scenario();
    s.set_round(5).place_played_card(0, "E146");
    s.set_good(0, Good::Clay, 5);
    let previous = s.player(0).clone();
    s.add_major(0, Improvement::Fireplace2);

    let transition = dispatch_clay_on(&mut s, &previous, Improvement::Fireplace2);
    assert!(
        matches!(transition, Transition::Paused(_)),
        "the major build must pause on the E146 offer"
    );
    let pending = s
        .game
        .pending
        .as_ref()
        .expect("the pause carries a pending decision");
    match &pending.kind {
        PendingKind::AfterImprovementPrintedCostGain {
            source_card,
            improvement,
            gains,
        } => {
            assert_eq!(source_card, "E146");
            assert_eq!(improvement, "Fireplace2");
            assert_eq!(
                gains,
                &[(Good::Clay, 2)],
                "the offer equals the Fireplace's printed cost"
            );
        }
        other => panic!("expected AfterImprovementPrintedCostGain, got {other:?}"),
    }
    assert_eq!(
        s.good(0, Good::Clay),
        5,
        "nothing is granted before the decision resolves"
    );
    assert_eq!(
        s.game.public.card_uses_game.get("E146"),
        Some(&1),
        "the offer already consumed the game-long use"
    );

    stamp(&mut s);
    s.resolve_pending(PendingResolution::AfterImprovementPrintedCostGain { confirmed: false })
        .expect("declined decision must resolve");
    assert_eq!(s.good(0, Good::Clay), 5, "declining grants nothing");
    assert!(!s.game.has_pending(), "decision is cleared");
    s.game.validate().expect("game stays valid after decline");
}

/// E146-once-per-game: after the first offer (accepted), a second major
/// build in the same game completes without any offer and without touching
/// the ledger.
#[test]
fn e146_once_per_game() {
    let mut s = e146_scenario();
    s.set_round(5).place_played_card(0, "E146");
    s.set_good(0, Good::Clay, 8);
    let clay_before = s.good(0, Good::Clay);

    // First build: Fireplace2 (printed cost 2 clay) — pause, accept.
    let previous = s.player(0).clone();
    s.add_major(0, Improvement::Fireplace2);
    let first = dispatch_clay_on(&mut s, &previous, Improvement::Fireplace2);
    assert!(matches!(first, Transition::Paused(_)));
    stamp(&mut s);
    s.resolve_pending(PendingResolution::AfterImprovementPrintedCostGain { confirmed: true })
        .expect("first offer must resolve");
    assert_eq!(
        s.good(0, Good::Clay),
        clay_before + 2,
        "2 clay gained from the supply"
    );
    assert_eq!(s.game.public.card_uses_game.get("E146"), Some(&1));

    // Second build: Well (printed cost 1 wood + 3 stone) — no offer.
    let previous = s.player(0).clone();
    s.add_major(0, Improvement::Well);
    let second = dispatch_clay_on(&mut s, &previous, Improvement::Well);
    assert!(
        matches!(second, Transition::Completed),
        "the spent ability must not offer again"
    );
    assert!(!s.game.has_pending());
    assert_eq!(s.game.public.card_uses_game.get("E146"), Some(&1));
    assert_eq!(s.good(0, Good::Clay), clay_before + 2, "no further gains");
    s.game.validate().expect("game stays valid");
}

/// E146-major-buy: an end-to-end major purchase (Detail::Buy) offers the
/// printed clay through the clay-construction scan; the one-shot apply
/// auto-takes it in the no-pause context, so the payment and the gain
/// cancel exactly.
#[test]
fn e146_major_buy() {
    let mut s = e146_scenario();
    s.set_round(1)
        .reveal_round_card(RoundCard::MajorImprovement)
        .place_played_card(0, "E146");
    s.set_good(0, Good::Clay, 6);

    s.apply(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    )
    .expect("Fireplace2 purchase with the E146 auto-take");

    assert_eq!(
        s.good(0, Good::Clay),
        6,
        "2 clay paid for the Fireplace and 2 clay of printed cost gained"
    );
    assert!(s.player(0).improvements.contains(&Improvement::Fireplace2));
    assert_eq!(s.game.public.card_uses_game.get("E146"), Some(&1));
    assert!(!s.game.has_pending());
    s.game
        .validate()
        .expect("game stays valid after the major buy");
}

/// E146-hearth-exchange: exchanging Fireplace3 for Cooking Hearth5 (the
/// wiki-confirmed exchange trigger) gains the Hearth's5 printed clay — the
/// improvement list only swaps one card for another, so a length-based
/// "bought" detection would miss it.
#[test]
fn e146_hearth_exchange() {
    let mut s = e146_scenario();
    s.set_round(1)
        .reveal_round_card(RoundCard::MajorImprovement)
        .place_played_card(0, "E146");
    s.add_major(0, Improvement::Fireplace3);
    s.set_good(0, Good::Clay, 0);

    s.apply(
        Space::MajorImprovement,
        Detail::BuyWithMode {
            improvement: Improvement::Hearth5,
            instant_baking: vec![],
            mode: PurchaseMode::Exchange(Improvement::Fireplace3),
        },
    )
    .expect("Fireplace3-to-Hearth5 exchange with the E146 auto-take");

    assert_eq!(
        s.good(0, Good::Clay),
        5,
        "the Hearth's5 printed clay arrives from the general supply"
    );
    assert!(s.player(0).improvements.contains(&Improvement::Hearth5));
    assert!(!s.player(0).improvements.contains(&Improvement::Fireplace3));
    assert_eq!(s.game.public.card_uses_game.get("E146"), Some(&1));
    assert!(!s.game.has_pending());
    s.game
        .validate()
        .expect("game stays valid after the exchange");
}

/// E146-food-cost: B010 移動住宅 (printed cost: 3 wood + 3 food) yields
/// BOTH building-resource and food components — the wiki's
/// 移動住宅食料コストも返る case.
#[test]
fn e146_food_cost() {
    let mut s = e146_scenario();
    s.set_round(2)
        .place_played_card(0, "E146")
        .give_hand_card(0, "B010");
    s.set_good(0, Good::Wood, 10).set_good(0, Good::Food, 5);
    let wood_before = s.good(0, Good::Wood);
    let food_before = s.good(0, Good::Food);
    // The Meeting Place action also hands over its accumulated food (the
    // space's own yield), so the expected food delta folds it in.
    let meeting_food = s
        .game
        .public
        .accumulations
        .get(&Space::MeetingPlace)
        .copied()
        .unwrap_or(0);

    s.play_minor("B010")
        .expect("B010 play must pause on the E146 offer and auto-accept");

    assert_eq!(
        s.good(0, Good::Wood),
        wood_before,
        "3 wood paid and 3 wood of printed cost gained"
    );
    assert_eq!(
        s.good(0, Good::Food),
        food_before + meeting_food,
        "3 food paid and 3 food of printed cost gained; only the Meeting Place yield moves the rest"
    );
    assert_eq!(s.game.public.card_uses_game.get("E146"), Some(&1));
    assert!(!s.game.has_pending());
    s.game
        .validate()
        .expect("game stays valid after the food offer");
}

/// E146-grain-cost-no-trigger: B008's printed cost is1 grain only, and
/// crop cost components stay withheld while their printed-cost handling is
/// unresolved in the spec record — so nothing is offered, nothing is
/// gained from the supply, and the game-long use stays unconsumed.
#[test]
fn e146_grain_cost_no_trigger() {
    let mut s = e146_scenario();
    s.set_round(2)
        .place_played_card(0, "E146")
        .give_hand_card(0, "B008");
    s.set_good(0, Good::Grain, 1);

    s.play_minor("B008")
        .expect("B008 play completes without an E146 offer");

    assert_eq!(
        s.game.public.card_uses_game.get("E146"),
        None,
        "an offer with nothing to gain never consumes the use"
    );
    assert!(!s.game.has_pending());
    assert!(
        !s.hand(0).iter().any(|id| id == "B008"),
        "B008 itself was played (its post-play destination passes it left)"
    );
    s.game.validate().expect("game stays valid");
}

/// E146-mixed-cost-partial: C059's printed cost mixes stone and vegetable;
/// only the confirmed stone part is offered (partial gain, conservative
/// reading), the vegetable part stays withheld, and the use is consumed.
#[test]
fn e146_mixed_cost_partial() {
    let mut s = e146_scenario();
    s.set_round(2)
        .place_played_card(0, "E146")
        .give_hand_card(0, "C059");
    s.set_good(0, Good::Stone, 5)
        .set_good(0, Good::Vegetable, 3);
    let stone_before = s.good(0, Good::Stone);
    let veg_before = s.good(0, Good::Vegetable);

    s.play_minor("C059")
        .expect("C059 play must pause on the partial E146 offer and auto-accept");

    assert_eq!(
        s.good(0, Good::Stone),
        stone_before,
        "2 stone paid and 2 stone of printed cost gained"
    );
    assert_eq!(
        s.good(0, Good::Vegetable),
        veg_before - 1,
        "the vegetable cost component is paid but not offered back"
    );
    assert_eq!(s.game.public.card_uses_game.get("E146"), Some(&1));
    assert!(!s.game.has_pending());
    s.game
        .validate()
        .expect("game stays valid after the partial offer");
}

/// E146-resume-offer: a minor improvement whose OWN on-play decision
/// (E018's optional food-for-plow `SpendResource`) pauses the chain first
/// still receives the E146 offer on the `BeforePostWork` resume, which
/// runs the same idempotent helper. Both decisions resolve through the
/// one-shot default (decline E018's optional spend, accept E146's offer).
#[test]
fn e146_resume_offer() {
    let mut s = e146_scenario();
    s.set_round(2)
        .place_played_card(0, "E146")
        .place_played_card(0, "E018");
    // Satisfy E018's printed4-occupation prerequisite so its optional
    // spend offer is real, and hand A015 to the active player.
    s.add_played_occupations(0, 4, &[])
        .give_hand_card(0, "A015");
    s.set_good(0, Good::Wood, 4).set_good(0, Good::Food, 2);
    let wood_before = s.good(0, Good::Wood);

    s.play_minor("A015").expect(
        "A015 play pauses on E018's own decision, resumes into the E146 offer, and both resolve",
    );

    assert_eq!(
        s.good(0, Good::Wood),
        wood_before,
        "1 wood paid for A015 and 1 wood of printed cost gained from the resume-path offer"
    );
    assert_eq!(
        s.game.public.card_uses_game.get("E146"),
        Some(&1),
        "the BeforePostWork resume consumed the game-long use"
    );
    assert!(!s.game.has_pending());
    s.game
        .validate()
        .expect("game stays valid after the resume offer");
}

/// E146-other-player-no-trigger: E146 belongs to player 1; player 0's
/// minor play and major purchase never offer and never touch player 1's
/// game-long use.
#[test]
fn e146_other_player_no_trigger() {
    let mut s = e146_scenario();
    s.set_round(2)
        .reveal_round_card(RoundCard::MajorImprovement)
        .place_played_card(1, "E146")
        .give_hand_card(0, "A015");
    s.set_good(0, Good::Wood, 4).set_good(0, Good::Clay, 6);

    // Player 0 plays a minor: pays the cost, gains nothing from E146.
    s.play_minor("A015")
        .expect("A015 play by the non-owner completes normally");
    assert_eq!(
        s.good(0, Good::Wood),
        3,
        "the non-owner pays A015's cost without an E146 gain"
    );
    assert_eq!(s.game.public.card_uses_game.get("E146"), None);

    // The MeetingPlace placement rotated the active player; the buy below
    // must run as player 0 again.
    s.game.public.active_player = 0;

    // Player 0 buys a major: pays the clay, gains nothing from E146.
    s.apply(
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    )
    .expect("Fireplace2 purchase by the non-owner completes normally");
    assert_eq!(
        s.good(0, Good::Clay),
        4,
        "the non-owner pays the Fireplace's cost without an E146 gain"
    );
    assert_eq!(s.game.public.card_uses_game.get("E146"), None);
    assert!(!s.game.has_pending());
    s.game.validate().expect("game stays valid");
}

#[test]
fn e146_real_saved_game_use_must_match_logged_replay() {
    use agricola_re_ai::cards::{
        card_set_for_game, verified_after_worker_space_cards, verified_band_e_cards, CardKind,
    };
    use agricola_re_ai::engine::Action;
    use agricola_re_ai::model::{Config, Game};

    let mut set = card_set_for_game(2, true);
    let featured = ["E146", "A015"];
    // As in the existing scenarios, use the original canonical definition
    // in this test deal if absent from the normal pool.
    for def in verified_band_e_cards()
        .into_iter()
        .chain(verified_after_worker_space_cards())
    {
        if featured.contains(&def.id.as_str()) && set.definition(&def.id).is_none() {
            set.definitions.push(def);
        }
    }
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            hand.extend(
                deck.by_ref()
                    .take(if seat == 0 { 6 } else { 7 })
                    .map(|card| card.id.clone()),
            );
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 146,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        game.apply(Action { space, detail }).unwrap();
    };
    work(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E146".into(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 2);
    let wood_before = game.public.players[0].supply.wood;
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "A015".into(),
            },
        })
        .unwrap()
    else {
        panic!("E146 must offer the printed cost of A015");
    };
    assert!(matches!(
        &offer.kind,
        PendingKind::AfterImprovementPrintedCostGain { source_card, gains, .. }
            if source_card == "E146" && gains == &[(Good::Wood, 1)]
    ));
    for confirmed in [true, false] {
        let mut branch = game.clone();
        branch
            .resolve_pending_and_resume(PendingResolution::AfterImprovementPrintedCostGain {
                confirmed,
            })
            .unwrap();
        assert_eq!(
            branch.public.players[0].supply.wood,
            wood_before - u32::from(!confirmed)
        );
        assert_eq!(branch.public.card_uses_game.get("E146"), Some(&1));
        assert_eq!(
            Game::load_json(&branch.save_json().unwrap())
                .unwrap()
                .public,
            branch.public
        );

        let mut forged = branch.clone();
        assert_eq!(forged.public.card_uses_game.remove("E146"), Some(1));
        assert_eq!(forged.state_hash(), branch.state_hash());
        assert_ne!(forged.integrity_hash(), branch.integrity_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved E146 game use"), "{error}");

        work(&mut branch, 1, Space::Forest, Detail::None);
        work(&mut branch, 0, Space::ClayPit, Detail::None);
        work(&mut branch, 1, Space::Fishing, Detail::None);
        loop {
            assert!(branch.public.round <= 4);
            work(&mut branch, 0, Space::ClayPit, Detail::None);
            work(&mut branch, 1, Space::Forest, Detail::None);
            if branch.legal_spaces().contains(&Space::MajorImprovement) {
                break;
            }
            work(&mut branch, 0, Space::Fishing, Detail::None);
            work(&mut branch, 1, Space::DayLaborer, Detail::None);
        }
        let transition = branch
            .apply_with_decisions(Action {
                space: Space::MajorImprovement,
                detail: Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            })
            .unwrap();
        assert!(!matches!(
            transition,
            Transition::Paused(ref offer)
                if matches!(&offer.kind, PendingKind::AfterImprovementPrintedCostGain { source_card, .. } if source_card == "E146")
        ));
        assert_eq!(branch.public.card_uses_game.get("E146"), Some(&1));
    }
}
