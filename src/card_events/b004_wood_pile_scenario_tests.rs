//! B004 薪の山 (Wood Pile) scenario tests through real `Game` actions.
//!
//! The printed text (ledger `card_text`, `data/bga-card-specs/B004.json`): on
//! play, gain 1 wood per own person currently placed on an accumulation
//! space, then pass the card to the left neighbor's hand instead of keeping
//! it in front of the owner. These scenarios pin the three contract cases in
//! `data/bga-card-tests/B004.json` (normal / zero / non-accumulation
//! ignored), the own-person scope boundary (opponents' accumulation
//! placements and the owner's non-accumulation placements never count), the
//! costless play, and the play-time evaluation across the round boundary.

use crate::cards::{
    card_set_for_game, verified_band_b_cards, CardDefinition, CardEffect, CardKind, CardSet,
    PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Space, Supply};
use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

const CARD: &str = "B004";
const SPEC: &str = include_str!("../../data/bga-card-specs/B004.json");
const TESTS: &str = include_str!("../../data/bga-card-tests/B004.json");

fn occ_filler(index: usize) -> String {
    format!("B004_SCEN_OCC_{index}")
}

fn min_filler(index: usize) -> String {
    format!("B004_SCEN_MIN_{index}")
}

fn plain_card(id: String, kind: CardKind) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id,
        kind,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    }
}

/// B004 plus inert filler cards for four hands of seven occupations and
/// seven minor improvements each (`CardState::from_hands` demands exact
/// counts).
fn game_set() -> CardSet {
    let mut definitions = verified_band_b_cards()
        .into_iter()
        .filter(|card| card.id == CARD)
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 1, "B004 must be defined exactly once");
    for index in 0..28 {
        definitions.push(plain_card(occ_filler(index), CardKind::Occupation));
    }
    for index in 0..27 {
        definitions.push(plain_card(min_filler(index), CardKind::MinorImprovement));
    }
    let set = CardSet { definitions };
    set.validate(4)
        .expect("the B004 scenario set must validate");
    set
}

fn game_hands() -> Vec<Vec<String>> {
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
    hands[0].push(CARD.to_owned());
    for index in 0..6 {
        hands[0].push(min_filler(index));
    }
    for (seat, hand) in hands.iter_mut().enumerate().skip(1) {
        for offset in 0..7 {
            hand.push(min_filler(6 + (seat - 1) * 7 + offset));
        }
    }
    for (seat, hand) in hands.iter_mut().enumerate() {
        for offset in 0..7 {
            hand.push(occ_filler(seat * 7 + offset));
        }
    }
    hands
}

fn new_game() -> Game {
    new_game_with_start_player(0)
}

fn new_game_with_start_player(start_player: usize) -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 404,
            additional_action_space_enabled: false,
        },
        game_set(),
        game_hands(),
        start_player,
    )
    .expect("the B004 scenario game must be constructible")
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

/// Apply `action` for `seat`, failing loudly on turn-order drift or an
/// unexpected decision pause.
fn take_action(game: &mut Game, seat: usize, action: Action) {
    assert_eq!(
        game.public.active_player, seat,
        "seat {seat} must act for {action:?}"
    );
    game.apply(action)
        .unwrap_or_else(|err| panic!("the placement must be legal: {err}"));
    assert!(!game.has_pending(), "no decision pause is expected");
}

fn take(game: &mut Game, seat: usize, space: Space) {
    take_action(game, seat, work(space));
}

fn play_b004() -> Action {
    Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: CARD.to_owned(),
        },
    }
}

fn wood(game: &Game, seat: usize) -> u32 {
    game.public.players[seat].supply.wood
}

fn supplies(game: &Game) -> Vec<Supply> {
    game.public
        .players
        .iter()
        .map(|player| player.supply.clone())
        .collect()
}

#[test]
fn b004_definition_and_spec_match_the_printed_text() {
    let set = card_set_for_game(4, true);
    let card = set
        .definition(CARD)
        .expect("B004 must sit in the four-player card pool");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty(), "the printed card has no play cost");
    assert_eq!(card.points, 0, "the printed card has no victory points");
    assert!(
        card.use_limit.is_none(),
        "the printed card has no use limit"
    );
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(card.effects.len(), 2, "the gain plus the pass-left move");
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::OnPlayGainWoodPerAccumulationSpace)));
    assert!(card
        .effects
        .iter()
        .any(|effect| matches!(effect, CardEffect::PostPlayPassLeft)));
    assert!(
        !card
            .effects
            .iter()
            .any(|effect| matches!(effect, CardEffect::Prerequisite { .. })),
        "B004 prints no prerequisite"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("B004 specification JSON");
    assert_eq!(spec["play"]["action"], "minor_improvement");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "left_neighbor_hand");
    assert_eq!(spec["bga"]["eligibility"]["2"], "yes");
    assert_eq!(spec["bga"]["eligibility"]["3"], "yes");
    assert_eq!(spec["bga"]["eligibility"]["4"], "yes");
    assert_eq!(spec["effects"][0]["trigger"], "on_play");
    assert_eq!(spec["effects"][0]["snapshot"], "before_effect");
    let step = &spec["effects"][0]["steps"][0];
    assert_eq!(step["operation"], "gain_resource");
    assert_eq!(step["target"], "owner");
    assert_eq!(step["params"]["good"], "wood");
    assert_eq!(step["params"]["amount"]["op"], "per");
    assert_eq!(step["params"]["amount"]["args"][0]["op"], "count");
    assert_eq!(
        step["params"]["amount"]["args"][0]["args"][0],
        "person_on_accumulation_space"
    );

    let tests: serde_json::Value = serde_json::from_str(TESTS).expect("B004 test contract");
    let contract_ids: Vec<&str> = tests["cases"]
        .as_array()
        .expect("contract cases")
        .iter()
        .map(|case| case["id"].as_str().expect("case id"))
        .collect();
    let spec_ids: Vec<&str> = spec["review"]["test_case_ids"]
        .as_array()
        .expect("spec test_case_ids")
        .iter()
        .map(|id| id.as_str().expect("test case id"))
        .collect();
    assert_eq!(
        contract_ids, spec_ids,
        "spec test_case_ids must match the contract JSON"
    );
    assert_eq!(
        contract_ids,
        ["B004-normal", "B004-zero", "B004-non-accumulation-ignored"]
    );
}

#[test]
fn b004_costs_nothing_grants_nothing_without_own_accumulation_and_passes_left() {
    let mut game = new_game();
    // Contract `B004-zero` plus the cost contract: the printed cost is
    // empty, so no supply leaves the owner, and with no own person on an
    // accumulation space no wood arrives either.
    game.public.players[0].supply.set(Good::Food, 2);
    let before = supplies(&game);

    take_action(&mut game, 0, play_b004());

    assert_eq!(
        supplies(&game),
        before,
        "B004 prints no cost and grants nothing with zero own accumulation persons"
    );
    assert!(
        !game.cards.hands[0].iter().any(|card| card == CARD),
        "the card leaves the owner's hand"
    );
    assert!(
        game.cards.hands[1].iter().any(|card| card == CARD),
        "the card passes to the left neighbor (seat 1)"
    );
    assert!(
        !game.public.players[0]
            .played_cards
            .iter()
            .any(|card| card == CARD),
        "the card does not stay in front of the owner"
    );
}

#[test]
fn b004_grants_one_wood_per_own_accumulation_person() {
    let mut game = new_game();
    // Contract `B004-normal` counts TWO own persons on accumulation spaces;
    // a third worker lets the owner stand on two accumulation spaces before
    // the play consumes the Meeting Place placement.
    game.public.players[0].family = 3;
    game.public.work_quota[0] = 3;

    take(&mut game, 0, Space::Forest);
    take(&mut game, 1, Space::ClayPit);
    take(&mut game, 2, Space::GrainSeeds);
    take(&mut game, 3, Space::DayLaborer);
    take(&mut game, 0, Space::Copse);
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::Fishing);
    take(&mut game, 3, Space::Grove);
    assert_eq!(
        game.public.active_player, 0,
        "the quota [3,2,2,2] brings the owner back for the play"
    );
    let wood_before = wood(&game, 0);
    let others_before: Vec<u32> = (1..4).map(|seat| wood(&game, seat)).collect();

    take_action(&mut game, 0, play_b004());

    assert_eq!(
        wood(&game, 0),
        wood_before + 2,
        "contract B004-normal: two own accumulation persons grant two wood"
    );
    for (offset, before) in others_before.iter().enumerate() {
        assert_eq!(
            wood(&game, offset + 1),
            *before,
            "B004 grants wood only to its owner"
        );
    }
    assert!(
        game.cards.hands[1].iter().any(|card| card == CARD),
        "the card passes to the left neighbor"
    );
    assert_eq!(
        game.public.round, 2,
        "the play fills the owner's quota and closes round 1"
    );
}

#[test]
fn b004_ignores_the_owners_non_accumulation_placements() {
    let mut game = new_game();
    // Contract `B004-non-accumulation-ignored`: one own accumulation person
    // plus two own non-accumulation persons grant exactly one wood.
    game.public.players[0].family = 4;
    game.public.work_quota[0] = 4;

    take(&mut game, 0, Space::Forest);
    take(&mut game, 1, Space::ClayPit);
    take(&mut game, 2, Space::Fishing);
    take(&mut game, 3, Space::ReedBank);
    take(&mut game, 0, Space::GrainSeeds);
    take(&mut game, 1, Space::Copse);
    take(&mut game, 2, Space::Grove);
    take(&mut game, 3, Space::Hollow);
    take(&mut game, 0, Space::DayLaborer);
    assert_eq!(
        game.public.active_player, 0,
        "the quota [4,2,2,2] brings the owner back for the play"
    );
    let wood_before = wood(&game, 0);

    take_action(&mut game, 0, play_b004());

    assert_eq!(
        wood(&game, 0),
        wood_before + 1,
        "contract B004-non-accumulation-ignored: only the single own \
         accumulation person counts"
    );
    assert!(game.cards.hands[1].iter().any(|card| card == CARD));
}

#[test]
fn b004_counts_only_the_owners_own_accumulation_persons() {
    // (i) The owner has stood on a non-accumulation space while two
    // opponents hold accumulation spaces: no wood.
    let mut own_non_accum = new_game();
    take(&mut own_non_accum, 0, Space::GrainSeeds);
    take(&mut own_non_accum, 1, Space::Forest);
    take(&mut own_non_accum, 2, Space::DayLaborer);
    take(&mut own_non_accum, 3, Space::ClayPit);
    let own_before = wood(&own_non_accum, 0);
    take_action(&mut own_non_accum, 0, play_b004());
    assert_eq!(
        wood(&own_non_accum, 0),
        own_before,
        "the owner's non-accumulation placements grant nothing"
    );
    assert!(own_non_accum.cards.hands[1].iter().any(|card| card == CARD));

    // (ii) The owner has placed no worker at all this round while two
    // opponents hold accumulation spaces: no wood. This pins the printed
    // own-person scope — only the owner's own persons standing on
    // accumulation spaces count, never the round's global used-space set.
    let mut opponent_only = new_game_with_start_player(1);
    take(&mut opponent_only, 1, Space::Forest);
    take(&mut opponent_only, 2, Space::ClayPit);
    take(&mut opponent_only, 3, Space::GrainSeeds);
    let opponent_before = wood(&opponent_only, 0);
    take_action(&mut opponent_only, 0, play_b004());
    assert_eq!(
        wood(&opponent_only, 0),
        opponent_before,
        "opponents' accumulation placements never feed B004"
    );
    assert!(opponent_only.cards.hands[1].iter().any(|card| card == CARD));

    // (iii) One own accumulation person plus one opponent's accumulation
    // person grants exactly one wood, not two.
    let mut mixed = new_game();
    take(&mut mixed, 0, Space::Forest);
    take(&mut mixed, 1, Space::ClayPit);
    take(&mut mixed, 2, Space::GrainSeeds);
    take(&mut mixed, 3, Space::DayLaborer);
    let mixed_before = wood(&mixed, 0);
    take_action(&mut mixed, 0, play_b004());
    assert_eq!(
        wood(&mixed, 0),
        mixed_before + 1,
        "one own plus one opponent's accumulation person grants exactly one wood"
    );
}

#[test]
fn b004_counts_only_placements_still_standing_at_play_time() {
    let mut game = new_game();
    // Round 1: the owner stands on an accumulation space but keeps the card.
    take(&mut game, 0, Space::Forest);
    take(&mut game, 1, Space::GrainSeeds);
    take(&mut game, 2, Space::DayLaborer);
    take(&mut game, 3, Space::ClayPit);
    take(&mut game, 0, Space::MeetingPlace);
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::Fishing);
    take(&mut game, 3, Space::Grove);
    assert_eq!(game.public.round, 2, "round 1 completes without a harvest");
    assert!(
        game.cards.hands[0].iter().any(|card| card == CARD),
        "the card is still in the owner's hand"
    );

    // Round 2: the workers returned home, so the round-scoped placement
    // history is empty when the owner plays first — the round-1 standing
    // person no longer counts.
    let wood_before = wood(&game, 0);
    take_action(&mut game, 0, play_b004());
    assert_eq!(
        wood(&game, 0),
        wood_before,
        "placements from earlier rounds are gone at play time"
    );
    assert!(game.cards.hands[1].iter().any(|card| card == CARD));

    // A placement made AFTER the play cannot feed the card retroactively:
    // it only yields the space's own accumulated goods.
    let expected = game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    let after_play = wood(&game, 0);
    take(&mut game, 1, Space::GrainSeeds);
    take(&mut game, 2, Space::DayLaborer);
    take(&mut game, 3, Space::ClayPit);
    take(&mut game, 0, Space::Forest);
    assert_eq!(
        wood(&game, 0),
        after_play + expected,
        "a later accumulation placement grants only the space's own goods"
    );
}

fn standard_game_with_seat_zero_cards(occupations: &[&str], minors: &[&str]) -> Game {
    let set = card_set_for_game(4, true);
    let mut hands = vec![Vec::new(); 4];
    for (kind, forced) in [
        (CardKind::Occupation, occupations),
        (CardKind::MinorImprovement, minors),
    ] {
        hands[0].extend(forced.iter().map(|id| (*id).to_owned()));
        let mut remaining = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !forced.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 { 7 - forced.len() } else { 7 };
            hand.extend(remaining.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 404,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("normal four-player pool with fixed starting hands")
}

#[test]
fn b004_played_by_a095_counts_the_anglers_current_fishing_worker_once() {
    let mut game = standard_game_with_seat_zero_cards(&["A095"], &[CARD]);
    take_action(
        &mut game,
        0,
        Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A095".into(),
            },
        },
    );
    take(&mut game, 1, Space::Forest);
    take(&mut game, 2, Space::ReedBank);
    take(&mut game, 3, Space::GrainSeeds);

    let before = wood(&game, 0);
    let transition = game
        .apply_with_decisions(work(Space::Fishing))
        .expect("the Fishing placement must be legal");
    let Transition::Paused(pending) = transition else {
        panic!("Fishing must offer A095's improvement action");
    };
    assert_eq!(pending.player, 0);
    assert!(!game.public.used_by_player[0].contains(&Space::Fishing));
    let PendingKind::MajorOrMinorImprovementAction {
        source_card,
        options,
        ..
    } = pending.kind
    else {
        panic!("expected A095's improvement action");
    };
    assert_eq!(source_card, "A095");
    let index = options
        .iter()
        .position(
            |item| matches!(item, MajorOrMinorOption::Minor { card_id, .. } if card_id == CARD),
        )
        .expect("B004 is a legal free minor");
    assert!(matches!(
        game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
            option: Some(index),
        })
        .expect("play B004 through A095"),
        Transition::Completed
    ));
    assert_eq!(wood(&game, 0), before + 1);
    assert!(game.public.used_by_player[0].contains(&Space::Fishing));
    assert!(game.cards.hands[1].iter().any(|card| card == CARD));
    game.validate().expect("valid state after the normal play");
    let reopened = Game::load_json(&game.save_json().unwrap()).expect("replay A095 and B004");
    assert_eq!(reopened.public, game.public);
    assert_eq!(reopened.cards, game.cards);
}

#[test]
fn b004_counts_two_own_workers_on_the_same_fishing_space() {
    let mut game = standard_game_with_seat_zero_cards(&["B151", "A095"], &[CARD, "B007"]);
    for occupation in ["B151", "A095"] {
        take_action(
            &mut game,
            0,
            Action {
                space: Space::Lessons,
                detail: Detail::PlayOccupation {
                    card_id: occupation.into(),
                },
            },
        );
        for (seat, space) in [
            (1, Space::Fishing),
            (2, Space::Forest),
            (3, Space::GrainSeeds),
            (0, Space::DayLaborer),
            (1, Space::ReedBank),
            (2, Space::ClayPit),
            (3, Space::TravelingPlayers),
        ] {
            take(&mut game, seat, space);
        }
    }
    assert_eq!(game.public.round, 3);

    let choose_minor = |game: &mut Game, target: &str| {
        let transition = game
            .apply_with_decisions(work(Space::Fishing))
            .expect("Fishing is legal");
        let Transition::Paused(pending) = transition else {
            panic!("the angler must offer an improvement");
        };
        let PendingKind::MajorOrMinorImprovementAction { options, .. } = pending.kind else {
            panic!("expected the angler's improvement action");
        };
        let index = options
            .iter()
            .position(|item| {
                matches!(item, MajorOrMinorOption::Minor { card_id, .. } if card_id == target)
            })
            .expect("the requested minor is payable");
        assert!(matches!(
            game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
                option: Some(index),
            })
            .expect("resolve the angler's minor"),
            Transition::Completed
        ));
    };

    choose_minor(&mut game, "B007");
    take(&mut game, 1, Space::Forest);
    take(&mut game, 2, Space::ReedBank);
    take(&mut game, 3, Space::GrainSeeds);
    let before = wood(&game, 0);
    choose_minor(&mut game, CARD);
    assert_eq!(wood(&game, 0), before + 2);
    assert_eq!(game.public.used_by_player[0].len(), 1);
    let workers = game
        .public
        .space_occupancy_ledger
        .occupants_of(Space::Fishing);
    assert_eq!(workers.len(), 2);
    assert!(workers.iter().all(|worker| worker.player == 0));
    assert!(game.cards.hands[1].iter().any(|card| card == CARD));
    game.validate().expect("valid game with both workers");
    let reopened = Game::load_json(&game.save_json().unwrap()).expect("replay both workers");
    assert_eq!(reopened.public, game.public);
    assert_eq!(reopened.cards, game.cards);
}
