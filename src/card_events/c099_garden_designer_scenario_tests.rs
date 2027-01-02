//! C099 ガーデンデザイナー (Garden Designer) scenario tests against the
//! printed definition (`data/bga-card-specs/C099.json`, ledger card_text)
//! and the round-14 EndOfHarvest decision window shared with D132 隠れ農夫.
//!
//! Printed text (ledger card_text, summarised): at the start of scoring you
//! may place any amount of food on your empty fields; a field holding
//! exactly 1 / 4 / 7 food scores 1 / 2 / 3 bonus points. Official erratum
//! (Lookout Games on BoardGameGeek thread 2326571): the placed food is
//! considered planted, so those fields leave the empty-field count (no
//! C033 緑化計画 double-count).
//!
//! The placement opens only at the END of the FINAL harvest — after
//! feeding and breeding settled the food supply, before the score is
//! finalized — so the food is spent exactly once and every later score
//! read sees the committed record instead of paying again.

use std::collections::BTreeMap;

use crate::cards::{all_per_card_definitions, CardDefinition, CardKind, CardSet};
use crate::harvest_window_and_adjacency::{HarvestDecisionChoice, HarvestSubStage};
use crate::model::{Config, Game, Good, Space};
use crate::pending::{PendingKind, PendingResolution, Transition};

/// The registered C099 definition from the auto-collected per-card catalog.
fn c099() -> CardDefinition {
    all_per_card_definitions()
        .into_iter()
        .find(|card| card.id == "C099")
        .expect("C099 must be defined in all_per_card_definitions")
}

fn filler(definitions: &mut Vec<CardDefinition>, id: String, kind: CardKind) {
    definitions.push(CardDefinition {
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        use_limit: None,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
}

/// A three-player game where seat `owner` (also the start player) is dealt
/// C099, plus C033 when `with_c033` is set. Every other hand slot is an
/// effect-less filler, so the final harvest offers exactly the owner's
/// garden-designer decision (and nothing cards-specific for other seats).
fn c099_dealt_game(owner: usize, with_c033: bool) -> Game {
    let mut definitions = vec![c099()];
    if with_c033 {
        definitions.push(crate::cards::card_definition("C033").unwrap());
    }
    let mut hands = vec![Vec::new(); 3];
    for (seat, hand) in hands.iter_mut().enumerate() {
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            for n in 0..7 {
                let id = if seat == owner && n == 0 {
                    match kind {
                        CardKind::Occupation => "C099".to_string(),
                        CardKind::MinorImprovement if with_c033 => "C033".to_string(),
                        _ => format!("C099_FIXTURE_{seat}_{kind:?}_{n}"),
                    }
                } else {
                    format!("C099_FIXTURE_{seat}_{kind:?}_{n}")
                };
                if id.starts_with("C099_FIXTURE") {
                    filler(&mut definitions, id.clone(), kind);
                }
                hand.push(id);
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

/// Play one round up to (and excluding) its final placement. Placements run
/// positions 0,1,2,0,1,2 and the owner is the start player, so position 0/3
/// are the owner's turns. The owner plays C099 in round 1, plows empty
/// fields (cells 2/3/7/12), collects food from Day Laborer / Fishing every
/// round, and (C033 variant) plays C033 in round 4 once fed. The returned
/// action is the round's sixth placement for the caller to apply.
fn c099_up_to_last_worker(game: &mut Game, with_c033: bool, plows: bool) -> crate::engine::Action {
    use crate::engine::Detail;
    let round = game.public.round;
    let owner_first = if round == 1 {
        (
            Space::Lessons,
            Detail::PlayOccupation {
                card_id: "C099".into(),
            },
        )
    } else {
        (Space::DayLaborer, Detail::None)
    };
    let plow = |cell: usize| (Space::Farmland, Detail::Plow { cell });
    let owner_second = match (round, with_c033, plows) {
        (1, _, true) => plow(2),
        (2, _, true) => plow(3),
        (3, true, true) => plow(7),
        (4, true, _) => (
            Space::MeetingPlace,
            Detail::PlayMinor {
                card_id: "C033".into(),
            },
        ),
        (5, true, true) => plow(12),
        _ => (Space::Fishing, Detail::None),
    };
    // The other four placements rotate through the remaining base spaces,
    // always distinct within the round and never the owner's spaces.
    let taken = [owner_first.0, owner_second.0];
    // Grove and Hollow are stage spaces that only unlock from round 2 (the
    // D132 scenario script avoids them in round 1 for the same reason), so
    // the round-1 rotation pool stays with the round-1 surface spaces.
    let pool: &[Space] = if round == 1 {
        &[
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Fishing,
            Space::DayLaborer,
        ]
    } else {
        &[
            Space::Forest,
            Space::ClayPit,
            Space::ReedBank,
            Space::Grove,
            Space::Hollow,
            Space::Fishing,
        ]
    };
    let mut candidates: Vec<Space> = pool
        .iter()
        .copied()
        .filter(|space| !taken.contains(space))
        .collect();
    let rotate_by = (round as usize) % candidates.len();
    candidates.rotate_left(rotate_by);
    let mut fills = candidates
        .into_iter()
        .take(4)
        .map(|space| (space, Detail::None));
    let script = vec![
        owner_first,
        fills.next().expect("four filler placements per round"),
        fills.next().expect("four filler placements per round"),
        owner_second,
        fills.next().expect("four filler placements per round"),
        fills.next().expect("four filler placements per round"),
    ];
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
fn c099_play_to_round_14(game: &mut Game, with_c033: bool, plows: bool) {
    while game.public.round < 14 {
        let last = c099_up_to_last_worker(game, with_c033, plows);
        assert_eq!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Completed,
            "no decision may pause before the final harvest window"
        );
    }
}

/// The owner's round-14 EndOfHarvest garden-designer offer, after the final
/// worker. Returns (fields at offer time, food at offer time, bonus points).
fn c099_offer(game: &Game) -> (Vec<usize>, u32, i32) {
    let pending = game.pending().expect("the final harvest must offer C099");
    assert!(
        matches!(&pending.kind, PendingKind::HarvestDecisionWindow(payload)
        if payload.offer.player == 0
            && payload.offer.card_id == "C099"
            && payload.offer.stage == HarvestSubStage::EndOfHarvest
            && payload.offer.optional
            && payload.offer.follow_up.as_ref() == Some(
                &crate::harvest_window_and_adjacency::HarvestFollowUpAction::Custom(
                    "c099_garden_designer_food_placement".to_string(),
                ))),
        "the paused decision must be C099's own placement offer"
    );
    let owner = &game.public.players[0];
    (
        crate::bonus_scoring_ops::empty_field_indices(owner),
        owner.supply.get(Good::Food),
        owner.bonus_points,
    )
}

fn c099_resolution(placements: &BTreeMap<usize, u32>) -> PendingResolution {
    let object: serde_json::Map<String, serde_json::Value> = placements
        .iter()
        .map(|(cell, amount)| (cell.to_string(), serde_json::json!(amount)))
        .collect();
    PendingResolution::Custom {
        payload: serde_json::json!({ "placements": object }),
    }
}

#[test]
#[ignore]
fn c099_final_harvest_placement_scores_each_field_once() {
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, true);

    let last = c099_up_to_last_worker(&mut game, false, true);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    let (fields, food_before, bonus_before) = c099_offer(&game);
    assert!(fields.len() >= 2, "the owner plowed two fields: {fields:?}");
    assert!(food_before >= 8, "food gathered all game: {food_before}");

    // Contract cases C099-place-seven-food + C099-place-one-food combined:
    // 7 food on one field (+3) and 1 on another (+1), spending exactly 8.
    let placements = BTreeMap::from([(fields[0], 7), (fields[1], 1)]);
    game.resolve_pending_and_resume(c099_resolution(&placements))
        .unwrap();
    assert!(game.public.finished && !game.has_pending());
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), food_before - 8);
    assert_eq!(owner.bonus_points, bonus_before + 4);
    assert_eq!(owner.garden_designer_food_on_fields, placements);

    // Re-reading the score never pays or charges again.
    let standings = crate::score::standings_for_game(&game).unwrap();
    let again = crate::score::standings_for_game(&game).unwrap();
    assert_eq!(again.scores[0], standings.scores[0]);
}

fn c099_decline() -> PendingResolution {
    PendingResolution::Custom {
        payload: serde_json::json!({ "placements": null }),
    }
}

#[test]
#[ignore]
fn c099_mixed_and_non_threshold_amounts_follow_the_contract() {
    // C099-mixed-amounts-per-field: 4 (+2) and 1 (+1) on different fields.
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, true);
    let last = c099_up_to_last_worker(&mut game, false, true);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    let (fields, food_before, bonus_before) = c099_offer(&game);
    let placements = BTreeMap::from([(fields[0], 4), (fields[1], 1)]);
    game.resolve_pending_and_resume(c099_resolution(&placements))
        .unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), food_before - 5);
    assert_eq!(owner.bonus_points, bonus_before + 3);
    assert_eq!(owner.garden_designer_food_on_fields, placements);

    // C099-non-threshold-amount: 2 food spends the food, scores nothing,
    // and still counts as planted for the empty-field count.
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, true);
    let last = c099_up_to_last_worker(&mut game, false, true);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    let (fields, food_before, bonus_before) = c099_offer(&game);
    let placements = BTreeMap::from([(fields[0], 2)]);
    game.resolve_pending_and_resume(c099_resolution(&placements))
        .unwrap();
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), food_before - 2);
    assert_eq!(owner.bonus_points, bonus_before);
    assert_eq!(owner.garden_designer_food_on_fields, placements);
    assert!(
        !crate::bonus_scoring_ops::empty_field_indices(owner).contains(&fields[0]),
        "placed food is considered planted"
    );
}

#[test]
#[ignore]
fn c099_decline_keeps_everything_and_matches_the_headless_default() {
    let mut interactive = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut interactive, false, true);
    let last = c099_up_to_last_worker(&mut interactive, false, true);
    assert!(matches!(
        interactive.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    let (_fields, food_before, bonus_before) = c099_offer(&interactive);

    interactive
        .resolve_pending_and_resume(c099_decline())
        .unwrap();
    assert!(interactive.public.finished && !interactive.has_pending());
    let owner = &interactive.public.players[0];
    assert_eq!(
        owner.supply.get(Good::Food),
        food_before,
        "a decline spends nothing"
    );
    assert_eq!(owner.bonus_points, bonus_before);
    assert!(owner.garden_designer_food_on_fields.is_empty());
    let declined_score = crate::score::standings_for_game(&interactive)
        .unwrap()
        .scores[0]
        .clone();

    // The one-shot headless path declines the optional placement through
    // the shared default and reaches the identical finished state: the
    // CPU/headless path never places food on the owner's behalf.
    let mut headless = c099_dealt_game(0, false);
    while headless.public.round < 14 {
        let last = c099_up_to_last_worker(&mut headless, false, true);
        headless
            .apply(crate::engine::Action {
                space: last.space,
                detail: last.detail,
            })
            .unwrap();
    }
    let last = c099_up_to_last_worker(&mut headless, false, true);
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
    assert_eq!(
        crate::score::standings_for_game(&headless).unwrap().scores[0],
        declined_score
    );
    assert!(headless.public.players[0]
        .garden_designer_food_on_fields
        .is_empty());
}

#[test]
#[ignore]
fn c099_placed_food_counts_as_planted_for_c033() {
    // C099-placed-food-counts-as-planted: with C033 in play, the field
    // holding placed food drops out of the empty-field count (Lookout
    // erratum), so C033 scores one tier lower than on the decline path.
    let run = |accept: bool| {
        let mut game = c099_dealt_game(0, true);
        c099_play_to_round_14(&mut game, true, true);
        let last = c099_up_to_last_worker(&mut game, true, true);
        assert!(matches!(
            game.apply_with_decisions(last).unwrap(),
            Transition::Paused(_)
        ));
        let (fields, food_before, _bonus) = c099_offer(&game);
        assert_eq!(fields.len(), 4, "four plowed empty fields: {fields:?}");
        if accept {
            // C099-place-four-food with the erratum side effect.
            let placements = BTreeMap::from([(fields[0], 4)]);
            game.resolve_pending_and_resume(c099_resolution(&placements))
                .unwrap();
            assert_eq!(
                crate::bonus_scoring_ops::empty_field_indices(&game.public.players[0]).len(),
                3,
                "the planted field leaves the empty count"
            );
        } else {
            game.resolve_pending_and_resume(c099_decline()).unwrap();
        }
        (game, food_before)
    };
    let (declined, declined_food) = run(false);
    let (placed, placed_food) = run(true);
    assert!(declined.public.finished && placed.public.finished);
    assert_eq!(
        placed.public.players[0].supply.get(Good::Food),
        placed_food - 4
    );
    assert_eq!(
        declined.public.players[0].supply.get(Good::Food),
        declined_food
    );
    assert!(placed.public.players[0]
        .garden_designer_food_on_fields
        .values()
        .any(|amount| *amount == 4));

    // Identical games except the placement: C033's tier drops 4-empty (2
    // points) to 3-empty (1 point), while C099 pays 2 points for the
    // 4-food field, so the placed run ends exactly 1 point ahead.
    let total = |g: &Game| crate::score::standings_for_game(g).unwrap().scores[0].total;
    assert_eq!(
        total(&placed) - total(&declined),
        1,
        "C099 +2 for the 4-food field, C033 -1 for the planted field"
    );
}

#[test]
#[ignore]
fn c099_tampered_placements_are_refused_without_spending() {
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, true);
    let last = c099_up_to_last_worker(&mut game, false, true);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    let (fields, food_before, bonus_before) = c099_offer(&game);

    // A room cell is not an empty field.
    let on_room = BTreeMap::from([(0usize, 7u32)]);
    assert!(game
        .resolve_pending_and_resume(c099_resolution(&on_room))
        .is_err());
    assert!(game.has_pending(), "refusals leave the decision open");
    // Spending food the owner does not hold.
    let overspend = BTreeMap::from([(fields[0], 255u32)]);
    assert!(game
        .resolve_pending_and_resume(c099_resolution(&overspend))
        .is_err());
    // A bare harvest-window Accept carries no per-field amounts.
    let bare_accept = PendingResolution::HarvestDecisionWindow {
        choice: HarvestDecisionChoice::Accept,
        chosen_follow_up: None,
        sites: vec![fields[0]],
    };
    assert!(game.resolve_pending_and_resume(bare_accept).is_err());
    // A malformed payload (negative amount) never reaches placement.
    let malformed = PendingResolution::Custom {
        payload: serde_json::json!({"placements": {"1": -1}}),
    };
    assert!(game.resolve_pending_and_resume(malformed).is_err());

    let owner = &game.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), food_before);
    assert_eq!(owner.bonus_points, bonus_before);
    assert!(owner.garden_designer_food_on_fields.is_empty());
    assert!(game.has_pending());

    game.resolve_pending_and_resume(c099_decline()).unwrap();
    assert!(game.public.finished);
}

#[test]
#[ignore]
fn c099_eight_food_scores_zero_but_spends_and_plants() {
    // Genuine R14: 8 food on one field is a legal arbitrary amount
    // (spec any_amount=true). It spends 8 food, scores 0 (not 1/4/7),
    // and the field counts as planted for the empty-field count.
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, true);
    let last = c099_up_to_last_worker(&mut game, false, true);
    assert!(matches!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Paused(_)
    ));
    let (fields, food_before, bonus_before) = c099_offer(&game);
    assert!(food_before >= 8, "food gathered all game: {food_before}");
    let placements = BTreeMap::from([(fields[0], 8)]);
    game.resolve_pending_and_resume(c099_resolution(&placements))
        .unwrap();
    assert!(game.public.finished && !game.has_pending());
    let owner = &game.public.players[0];
    assert_eq!(owner.supply.get(Good::Food), food_before - 8);
    assert_eq!(owner.bonus_points, bonus_before);
    assert_eq!(owner.garden_designer_food_on_fields, placements);
    assert!(
        !crate::bonus_scoring_ops::empty_field_indices(owner).contains(&fields[0]),
        "8-food placement is considered planted"
    );
    let standings = crate::score::standings_for_game(&game).unwrap();
    let again = crate::score::standings_for_game(&game).unwrap();
    assert_eq!(again.scores[0], standings.scores[0]);
}

#[test]
#[ignore]
fn c099_external_queued_offer_is_rejected() {
    // P1(2): an externally queued C099 offer must never produce a second
    // canonical offer. The maybe_pause guard rejects any queued C099
    // (fail-closed, D115 precedent), and the save loader rejects a
    // saved external queue. Decline-then-reoffer and split acceptance
    // onto another empty field are therefore impossible.
    use crate::harvest_window_and_adjacency::{
        HarvestDecisionOffer, HarvestFollowUpAction, QueuedHarvestOffer,
    };
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, true);
    let last = c099_up_to_last_worker(&mut game, false, true);
    // Forge a second C099 offer for another empty field (split acceptance)
    // and for a decline-then-reoffer path; both use the canonical
    // owner/stage/custom shape.
    game.enqueue_harvest_offer(QueuedHarvestOffer {
        offer: HarvestDecisionOffer {
            offer_id: "external-c099".into(),
            card_id: "C099".into(),
            player: 0,
            stage: HarvestSubStage::EndOfHarvest,
            discard_down_to: vec![],
            follow_up: Some(HarvestFollowUpAction::Custom(
                "c099_garden_designer_food_placement".to_string(),
            )),
            optional: true,
        },
        follow_up_choices: vec![],
    });
    let forged_before = game.save_json().unwrap();
    assert!(
        Game::load_json(&forged_before).is_err(),
        "saved external C099 queue must be rejected on load"
    );
    assert!(
        game.apply_with_decisions(last).is_err(),
        "queued C099 must be rejected at the harvest window"
    );
    assert!(!game.public.finished);
    assert!(game.public.players[0]
        .garden_designer_food_on_fields
        .is_empty());
}

#[test]
#[ignore]
fn c099_no_offer_without_empty_fields() {
    // Same owner, same card, but never plowed: no empty field exists at
    // scoring time, so the final harvest completes with no decision.
    let mut game = c099_dealt_game(0, false);
    c099_play_to_round_14(&mut game, false, false);
    let last = c099_up_to_last_worker(&mut game, false, false);
    assert_eq!(
        game.apply_with_decisions(last).unwrap(),
        Transition::Completed,
        "no empty field means no placement offer"
    );
    assert!(game.public.finished && !game.has_pending());
    assert!(game.public.players[0]
        .garden_designer_food_on_fields
        .is_empty());
}

pub(crate) fn c099_web_final_worker(owner: usize) -> (Game, crate::engine::Action) {
    let mut game = c099_dealt_game(owner, false);
    c099_play_to_round_14(&mut game, false, true);
    let last = c099_up_to_last_worker(&mut game, false, true);
    (game, last)
}
