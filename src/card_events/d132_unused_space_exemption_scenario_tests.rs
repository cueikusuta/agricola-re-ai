//! D132 隠れ農夫 (Hide Farmer) scenario tests against the printed definition
//! (`data/bga-card-specs/D132.json`, ledger card_text) and the round-14
//! EndOfHarvest decision window.
//!
//! Printed text (ledger card_text, summarised): at scoring, you may pay 1
//! food per unused farm space, for any number of them, and those spaces stop
//! counting as negative points.
//!
//! The decision opens only at the END of the FINAL harvest — after feeding
//! and breeding settled the food supply, before the score is finalized — so
//! the payment happens exactly once and every later score read (or
//! re-aggregation) sees the committed record instead of charging again.

use crate::cards::{
    verified_band_d_three_plus_player_cards, CardDefinition, CardKind, CardSet, PostPlayDestination,
};
use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
use crate::model::{Config, Game, Good, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};

/// The registered D132 definition from the band-D three-plus catalog.
fn d132() -> CardDefinition {
    verified_band_d_three_plus_player_cards()
        .into_iter()
        .find(|card| card.id == "D132")
        .expect("D132 must be defined in verified_band_d_three_plus_player_cards")
}

/// A three-player game where seat `owner` holds D132 in hand. Every other
/// hand slot is a filler with no effects, so the final harvest offers exactly
/// the owner's exemption decision.
fn d132_dealt_game_with_owner(owner: usize) -> Game {
    d132_dealt_game(owner, false)
}

fn d132_dealt_game(owner: usize, d099: bool) -> Game {
    let mut definitions = vec![d132()];
    if d099 {
        definitions.push(crate::cards::card_definition("D099").unwrap());
    }
    let mut hands = vec![Vec::new(); 3];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            if seat == owner {
                // The dealt kinds are only Occupation/MinorImprovement, so an
                // equality check keeps this exhaustive as CardKind grows.
                hand.push(
                    if kind == CardKind::Occupation {
                        "D132"
                    } else {
                        "D132_FILLER"
                    }
                    .to_string(),
                );
                if kind == CardKind::MinorImprovement {
                    // The owner's minor hand slot has no other definition;
                    // without this entry the set counts only 20 minors for
                    // three players (validate requires 7 per player) and
                    // from_hands rejects the unknown hand id.
                    definitions.push(CardDefinition {
                        id: "D132_FILLER".to_string(),
                        kind,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        use_limit: None,
                        post_play: PostPlayDestination::PlayedArea,
                    });
                }
            }
            let d099_slot = d099 && seat == owner && kind == CardKind::Occupation;
            if d099_slot {
                hand.push("D099".into());
            }
            for n in 0..if d099_slot {
                5
            } else if seat == owner {
                6
            } else {
                7
            } {
                let id = format!("D132_FIXTURE_{seat}_{kind:?}_{n}");
                hand.push(id.clone());
                definitions.push(CardDefinition {
                    id,
                    kind,
                    cost: vec![],
                    points: 0,
                    effects: vec![],
                    use_limit: None,
                    post_play: PostPlayDestination::PlayedArea,
                });
            }
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 42,
            additional_action_space_enabled: false,
        },
        CardSet { definitions },
        hands,
        owner,
    )
    .unwrap()
}

/// Play one round up to (and excluding) its final placement. The six
/// placements of a three-player round run seats 0,1,2,0,1,2, and every
/// action space is usable only once per round, so the script never repeats a
/// space. Round 1 opens with seat `owner` playing D132 through Lessons; from
/// round 2 the owner feeds from Day Laborer (2 food) while the other seats
/// split Fishing and the non-food spaces (base spaces only, no additional
/// spaces), leaving the owner with food to spare at the final harvest. The
/// returned action is the round's sixth placement for the caller to apply.
fn d132_up_to_last_worker(game: &mut Game) -> crate::engine::Action {
    let round = game.public.round;
    let script: Vec<(Space, crate::engine::Detail)> = if round == 1 {
        vec![
            (
                Space::Lessons,
                crate::engine::Detail::PlayOccupation {
                    card_id: "D132".into(),
                },
            ),
            (Space::DayLaborer, crate::engine::Detail::None),
            (Space::Fishing, crate::engine::Detail::None),
            (Space::Forest, crate::engine::Detail::None),
            (Space::ClayPit, crate::engine::Detail::None),
            (Space::ReedBank, crate::engine::Detail::None),
        ]
    } else {
        vec![
            if round == 2 && game.card_set.definition("D099").is_some() {
                (
                    Space::Lessons,
                    crate::engine::Detail::PlayOccupation {
                        card_id: "D099".into(),
                    },
                )
            } else {
                (Space::DayLaborer, crate::engine::Detail::None)
            },
            (Space::Fishing, crate::engine::Detail::None),
            (Space::Grove, crate::engine::Detail::None),
            (
                if game.card_set.definition("D099").is_some() {
                    Space::ClayPit
                } else {
                    Space::Hollow
                },
                crate::engine::Detail::None,
            ),
            (Space::Forest, crate::engine::Detail::None),
            (
                if game.card_set.definition("D099").is_some() {
                    Space::Hollow
                } else {
                    Space::ClayPit
                },
                crate::engine::Detail::None,
            ),
        ]
    };
    let mut placements = script.into_iter();
    for _ in 0..5 {
        let (space, detail) = placements.next().expect("six placements per round");
        game.apply(crate::engine::Action { space, detail }).unwrap();
    }
    let (space, detail) = placements.next().expect("six placements per round");
    crate::engine::Action { space, detail }
}

/// Run every round before the final one; each ends with the round boundary
/// completed and no pending decision.
fn d132_play_to_round_14(game: &mut Game) {
    while game.public.round < 14 {
        let last = d132_up_to_last_worker(game);
        assert_eq!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Completed,
            "no decision may pause before the final harvest window"
        );
    }
}

/// The owner's round-14 EndOfHarvest exemption offer, after the final worker.
fn d132_offer(game: &Game) -> &crate::harvest_window_and_adjacency::HarvestDecisionOffer {
    let pending = game.pending().expect("the final harvest must offer D132");
    assert!(
        matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
            if payload.offer.player == 0
                && payload.offer.card_id == "D132"
                && payload.offer.stage == HarvestSubStage::EndOfHarvest
                && payload.offer.optional
                && payload.offer.follow_up.as_ref() == Some(
                    &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                        "d132_unused_space_exemption".to_string(),
                    )),
        ),
        "the paused decision must be D132's own exemption offer"
    );
    let PendingKind::HarvestDecisionWindow(payload) = &pending.kind else {
        unreachable!("matched above")
    };
    &payload.offer
}

fn d132_resolution(choice: HarvestDecisionChoice, sites: Vec<usize>) -> PendingResolution {
    PendingResolution::HarvestDecisionWindow {
        choice,
        chosen_follow_up: None,
        sites,
    }
}

#[test]
fn d132_final_harvest_offer_pays_food_and_negates_the_penalty() {
    let mut game = d132_dealt_game_with_owner(0);
    d132_play_to_round_14(&mut game);

    let last = d132_up_to_last_worker(&mut game);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    d132_offer(&game);
    // Capture food after the round-14 harvest (feeding/breeding) but before
    // the D132 exemption decision. The harvest feeding consumes food, so the
    // pre-decision baseline is here, not at the start of round 14.
    let owner_food_before = game.public.players[0].supply.get(Good::Food);
    assert!(
        owner_food_before >= 1,
        "the rotation must leave the owner food to pay with"
    );

    // Accept: pay 1 food for the first unused farm space. The exemption is
    // committed once, the round boundary completes, and the finished game's
    // score shows the negated penalty.
    let site = crate::cards::unused_scoring_space_indices(&game.public.players[0])[0];
    let resolution = d132_resolution(HarvestDecisionChoice::Accept, vec![site]);
    assert_eq!(
        game.resolve_pending_and_resume(resolution).unwrap(),
        Transition::Completed
    );
    assert!(game.public.finished && !game.has_pending());
    let owner = &game.public.players[0];
    assert_eq!(
        owner.supply.get(Good::Food),
        owner_food_before - 1,
        "exactly one food is paid, once"
    );
    assert_eq!(owner.unused_space_food_exemptions, 1);

    let standings = crate::score::standings_with_cards(&game.public.players, &game.card_set);
    // 13 unused spaces (15 cells minus the two starting rooms) minus the one
    // exempted space.
    assert_eq!(standings.scores[0].categories["unused"], -12);
    // Re-reading the score never charges again.
    let again = crate::score::standings_with_cards(&game.public.players, &game.card_set);
    assert_eq!(again.scores[0], standings.scores[0]);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        owner_food_before - 1
    );
}

#[test]
fn d132_final_harvest_decline_keeps_the_penalty_and_matches_the_headless_default() {
    let mut interactive = d132_dealt_game_with_owner(0);
    d132_play_to_round_14(&mut interactive);

    let last = d132_up_to_last_worker(&mut interactive);
    assert!(matches!(
        interactive.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    d132_offer(&interactive);
    // Capture food after the round-14 harvest (feeding/breeding) but before
    // the D132 exemption decision. The harvest feeding consumes food, so the
    // pre-decision baseline is here, not at the start of round 14.
    let owner_food_before = interactive.public.players[0].supply.get(Good::Food);

    interactive
        .resolve_pending_and_resume(d132_resolution(HarvestDecisionChoice::Decline, vec![]))
        .unwrap();
    assert!(interactive.public.finished && !interactive.has_pending());
    assert_eq!(
        interactive.public.players[0].supply.get(Good::Food),
        owner_food_before,
        "a decline pays no food"
    );
    assert_eq!(
        interactive.public.players[0].unused_space_food_exemptions,
        0
    );
    let declined_score =
        crate::score::standings_with_cards(&interactive.public.players, &interactive.card_set)
            .scores[0]
            .clone();
    // 13 unused spaces: 15 cells minus the two starting rooms, and the
    // decline pays nothing.
    assert_eq!(declined_score.categories["unused"], -13);

    // The one-shot headless path declines the optional payment through the
    // shared default and reaches the identical finished state.
    let mut headless = d132_dealt_game_with_owner(0);
    while headless.public.round < 14 {
        let last = d132_up_to_last_worker(&mut headless);
        headless
            .apply(crate::engine::Action {
                space: last.space,
                detail: last.detail,
            })
            .unwrap();
    }
    let last = d132_up_to_last_worker(&mut headless);
    headless
        .apply(crate::engine::Action {
            space: last.space,
            detail: last.detail,
        })
        .unwrap();
    assert!(headless.public.finished && !headless.has_pending());
    assert_eq!(
        headless.state_hash(),
        interactive.state_hash(),
        "the interactive decline and the headless default agree"
    );
    let headless_score =
        crate::score::standings_with_cards(&headless.public.players, &headless.card_set).scores[0]
            .clone();
    assert_eq!(headless_score, declined_score);
}

#[test]
fn d132_partial_selection_exempts_only_the_chosen_spaces() {
    let mut game = d132_dealt_game_with_owner(0);
    d132_play_to_round_14(&mut game);
    let last = d132_up_to_last_worker(&mut game);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));

    // Two of the thirteen unused spaces (15 cells minus the two starting
    // rooms): the other eleven keep their -1.
    let sites = crate::cards::unused_scoring_space_indices(&game.public.players[0]);
    let sites = vec![sites[0], sites[1]];
    let food_before = game.public.players[0].supply.get(Good::Food);
    game.resolve_pending_and_resume(d132_resolution(HarvestDecisionChoice::Accept, sites))
        .unwrap();
    assert!(game.public.finished);
    let owner = &game.public.players[0];
    assert_eq!(owner.unused_space_food_exemptions, 2);
    assert_eq!(owner.supply.get(Good::Food), food_before - 2);
    let standings = crate::score::standings_with_cards(&game.public.players, &game.card_set);
    assert_eq!(standings.scores[0].categories["unused"], -11);
}

#[test]
fn d132_tampered_resolution_cannot_buy_off_a_used_space() {
    let mut game = d132_dealt_game_with_owner(0);
    d132_play_to_round_14(&mut game);
    let last = d132_up_to_last_worker(&mut game);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    d132_offer(&game);

    // A cell that is not an unused scoring space (out of range or used) must
    // be refused by the resolver instead of silently paying for nothing.
    let mut owner_copy = game.public.players[0].clone();
    owner_copy.farm[1].tile = crate::model::Tile::Room;
    game.public.players[0] = owner_copy;
    let resolution = d132_resolution(HarvestDecisionChoice::Accept, vec![1]);
    assert!(
        game.resolve_pending_and_resume(resolution).is_err(),
        "a used space can never be exempted"
    );
    assert_eq!(game.public.players[0].unused_space_food_exemptions, 0);
}

pub(crate) fn d132_web_final_worker(owner: usize, d099: bool) -> (Game, crate::engine::Action) {
    let mut game = d132_dealt_game(owner, d099);
    d132_play_to_round_14(&mut game);
    let last = d132_up_to_last_worker(&mut game);
    (game, last)
}
