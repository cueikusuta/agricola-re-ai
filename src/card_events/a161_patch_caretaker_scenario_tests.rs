//! A161 菜園の世話人 (Patch Caretaker) scenario tests through real `Game` actions.
//!
//! The printed text (ledger `card_text`, `data/bga-card-specs/A161.json`): each
//! time the owner uses an accumulation space after already taking the same kind
//! of goods from another accumulation space earlier in that work phase, gain 1
//! vegetable. These scenarios cover the trigger and its absence, the scope
//! boundaries (owner history, non-accumulation spaces, Meeting Place), the
//! costless play plus the Lessons occupation fee, and the timing before/after
//! the play across the work-phase reset.

use crate::cards::{
    card_set_for_game, verified_band_a_cards, CardDefinition, CardEffect, CardKind,
    CardRequirement, CardSet, PostPlayDestination,
};
use crate::engine::{Action, Detail};
use crate::model::{Config, Game, Good, Player, Space};
use std::collections::BTreeSet;

const CARD: &str = "A161";
const SPEC: &str = include_str!("../../data/bga-card-specs/A161.json");
const TESTS: &str = include_str!("../../data/bga-card-tests/A161.json");

fn occ_filler(index: usize) -> String {
    format!("A161_SCEN_OCC_{index}")
}

fn min_filler(index: usize) -> String {
    format!("A161_SCEN_MIN_{index}")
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

/// A161 plus inert filler cards for four hands of seven occupations and seven
/// minor improvements each (`CardState::from_hands` demands exact counts).
fn game_set() -> CardSet {
    let mut definitions = verified_band_a_cards()
        .into_iter()
        .filter(|card| card.id == CARD)
        .collect::<Vec<_>>();
    assert_eq!(definitions.len(), 1, "A161 must be defined exactly once");
    for index in 0..27 {
        definitions.push(plain_card(occ_filler(index), CardKind::Occupation));
    }
    for index in 0..28 {
        definitions.push(plain_card(min_filler(index), CardKind::MinorImprovement));
    }
    let set = CardSet { definitions };
    set.validate(4)
        .expect("the A161 scenario set must validate");
    set
}

fn game_hands() -> Vec<Vec<String>> {
    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
    hands[0].push(CARD.to_owned());
    for index in 0..6 {
        hands[0].push(occ_filler(index));
    }
    for (seat_offset, hand) in hands.iter_mut().skip(1).enumerate() {
        for offset in 0..7 {
            hand.push(occ_filler(6 + seat_offset * 7 + offset));
        }
    }
    for (seat, hand) in hands.iter_mut().enumerate() {
        for offset in 0..7 {
            hand.push(min_filler(seat * 7 + offset));
        }
    }
    hands
}

fn new_game() -> Game {
    Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 161,
            additional_action_space_enabled: false,
        },
        game_set(),
        game_hands(),
        0,
    )
    .expect("the A161 scenario game must be constructible")
}

fn work(space: Space) -> Action {
    Action {
        space,
        detail: Detail::None,
    }
}

fn play_occupation(card_id: &str) -> Action {
    Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: card_id.to_owned(),
        },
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

fn owner_vegetables(game: &Game) -> u32 {
    game.public.players[0].supply.vegetable
}

#[test]
fn a161_definition_and_spec_match_the_printed_text() {
    let set = card_set_for_game(4, true);
    let card = set.definition(CARD).expect("A161 in the four-player pool");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty(), "the printed card has no play cost");
    assert_eq!(card.points, 0, "the printed card has no victory points");
    assert!(card.use_limit.is_none(), "every qualifying use triggers");
    assert_eq!(card.post_play, PostPlayDestination::PlayedArea);
    assert_eq!(
        card.effects.len(),
        2,
        "prerequisite plus the trigger effect"
    );
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumPlayers(4)
        }
    )));
    assert!(card.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterWorkerGainIfSameGoodAccumulationUsed {
            good: Good::Vegetable,
            amount: 1,
        }
    )));
    assert!(
        card_set_for_game(2, true).definition(CARD).is_none(),
        "A161 is a four-player card"
    );
    assert!(
        card_set_for_game(3, true).definition(CARD).is_none(),
        "A161 is a four-player card"
    );

    let spec: serde_json::Value = serde_json::from_str(SPEC).expect("A161 specification JSON");
    assert_eq!(spec["play"]["action"], "occupation");
    assert_eq!(spec["play"]["cost"], serde_json::json!([]));
    assert_eq!(spec["play"]["prerequisites"], serde_json::json!([]));
    assert_eq!(spec["play"]["printed_points"], 0);
    assert_eq!(spec["post_play"]["destination"], "played_area");
    assert_eq!(spec["effects"][0]["trigger"], "after_worker_space");
    assert_eq!(
        spec["effects"][0]["conditions"][0]["params"]["space"],
        "any_accumulation"
    );
    assert_eq!(
        spec["effects"][0]["conditions"][1]["predicate"],
        "same_good_already_taken_this_work_phase"
    );
    assert_eq!(spec["effects"][0]["frequency"], "every_use");

    let tests: serde_json::Value = serde_json::from_str(TESTS).expect("A161 test contract");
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
}

#[test]
fn a161_costs_nothing_but_the_lessons_occupation_fee_still_gates_play() {
    let mut game = new_game();
    game.public.players[0].supply.set(Good::Food, 0);

    // The first occupation at Lessons pays no fee, and A161 prints no cost.
    take_action(&mut game, 0, play_occupation(CARD));
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "A161 prints no play cost and the first occupation is fee-free"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == CARD));
    assert!(!game.cards.hands[0].iter().any(|id| id == CARD));

    // Filler turns until seat 0 can visit Lessons again in the next round.
    take(&mut game, 1, Space::GrainSeeds);
    take(&mut game, 2, Space::DayLaborer);
    take(&mut game, 3, Space::Fishing);
    take(&mut game, 0, Space::ClayPit);
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::Forest);
    take(&mut game, 3, Space::Copse);
    assert_eq!(game.public.round, 2, "round 1 completes without a harvest");

    // The second occupation pays the standard Lessons fee of 1 food: with
    // food 0 the play is rejected and the game state stays unchanged...
    let second = occ_filler(0);
    let hand_before = game.cards.hands[0].clone();
    let played_before = game.public.players[0].played_cards.clone();
    let err = game
        .apply(play_occupation(second.as_str()))
        .expect_err("the Lessons fee must be payable");
    assert!(!err.is_empty(), "the rejection carries a reason");
    assert_eq!(
        game.cards.hands[0], hand_before,
        "a rejected play keeps the hand unchanged"
    );
    assert_eq!(
        game.public.players[0].played_cards, played_before,
        "a rejected play keeps the played area unchanged"
    );
    assert_eq!(game.public.players[0].supply.food, 0);

    // ...and with exactly 1 food the same play succeeds and pays the fee.
    game.public.players[0].supply.set(Good::Food, 1);
    take_action(&mut game, 0, play_occupation(second.as_str()));
    assert_eq!(
        game.public.players[0].supply.food, 0,
        "the Lessons fee is exactly 1 food"
    );
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == &second));
}

#[test]
fn a161_triggers_on_the_second_same_good_accumulation_use_of_the_work_phase() {
    let mut game = new_game();

    // Round 1: the owner takes wood BEFORE the card is in play, then plays
    // A161 at Lessons. Neither step grants a vegetable, and the play
    // placement seeds the earlier owner use into the work-phase history.
    take(&mut game, 0, Space::Forest);
    take(&mut game, 1, Space::GrainSeeds);
    take(&mut game, 2, Space::DayLaborer);
    take(&mut game, 3, Space::Fishing);
    take_action(&mut game, 0, play_occupation(CARD));
    assert_eq!(
        owner_vegetables(&game),
        0,
        "playing A161 itself grants nothing"
    );
    assert_eq!(
        game.public.players[0].work_phase_used_spaces,
        BTreeSet::from([Space::Forest, Space::Lessons]),
        "the play placement seeds the owner's earlier uses into the history"
    );
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::ClayPit);
    take(&mut game, 3, Space::Copse);
    assert_eq!(game.public.round, 2);
    assert_eq!(owner_vegetables(&game), 0);

    // Round 2: the history resets with the work phase, so the first wood use
    // of the new phase grants nothing...
    take(&mut game, 0, Space::Copse);
    assert_eq!(
        owner_vegetables(&game),
        0,
        "the first use of the work phase does not trigger"
    );
    assert_eq!(
        game.public.players[0].work_phase_used_spaces,
        BTreeSet::from([Space::Copse]),
        "the work-phase history resets at the round boundary"
    );
    take(&mut game, 1, Space::GrainSeeds);
    take(&mut game, 2, Space::DayLaborer);
    take(&mut game, 3, Space::Fishing);

    // ...while the second same-good use grants exactly one vegetable in
    // addition to the space's own goods, and only to the owner.
    game.public.accumulations.insert(Space::Grove, 2);
    let wood_before = game.public.players[0].supply.wood;
    take(&mut game, 0, Space::Grove);
    assert_eq!(
        owner_vegetables(&game),
        1,
        "the second same-good use triggers exactly one vegetable"
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_before + 2,
        "the space's own goods are taken as usual"
    );
    for player in game.public.players.iter().skip(1) {
        assert_eq!(player.supply.vegetable, 0, "the gain is owner-only");
    }

    // Finish round 2 and repeat with a clay pair in round 3: every
    // qualifying use of a work phase grants one more vegetable.
    take(&mut game, 1, Space::ReedBank);
    take(&mut game, 2, Space::ClayPit);
    take(&mut game, 3, Space::Forest);
    assert_eq!(game.public.round, 3);

    take(&mut game, 0, Space::ClayPit);
    assert_eq!(
        owner_vegetables(&game),
        1,
        "the first clay use of the phase does not trigger"
    );
    take(&mut game, 1, Space::GrainSeeds);
    take(&mut game, 2, Space::DayLaborer);
    take(&mut game, 3, Space::Fishing);
    take(&mut game, 0, Space::Hollow);
    assert_eq!(
        owner_vegetables(&game),
        2,
        "every qualifying use grants one more vegetable"
    );
}

#[test]
fn a161_does_not_trigger_for_a_different_good_or_a_non_accumulation_space() {
    // Subcase 1: a same-good wood prior exists in the work phase, but the
    // used space (Grain Seeds) is not an accumulation space.
    let mut non_accum = new_game();
    take_action(&mut non_accum, 0, play_occupation(CARD));
    take(&mut non_accum, 1, Space::Forest);
    take(&mut non_accum, 2, Space::ClayPit);
    take(&mut non_accum, 3, Space::ReedBank);
    take(&mut non_accum, 0, Space::Fishing);
    take(&mut non_accum, 1, Space::GrainSeeds);
    take(&mut non_accum, 2, Space::DayLaborer);
    take(&mut non_accum, 3, Space::Copse);
    assert_eq!(non_accum.public.round, 2);

    take(&mut non_accum, 0, Space::Grove);
    assert_eq!(
        owner_vegetables(&non_accum),
        0,
        "the first wood use of the phase never triggers"
    );
    take(&mut non_accum, 1, Space::DayLaborer);
    take(&mut non_accum, 2, Space::ReedBank);
    take(&mut non_accum, 3, Space::Fishing);
    take(&mut non_accum, 0, Space::GrainSeeds);
    assert_eq!(
        owner_vegetables(&non_accum),
        0,
        "a non-accumulation space never triggers A161"
    );

    // Subcase 2: the prior accumulation is wood while the used space
    // accumulates clay, so the same-good condition fails.
    let mut different = new_game();
    take_action(&mut different, 0, play_occupation(CARD));
    take(&mut different, 1, Space::GrainSeeds);
    take(&mut different, 2, Space::DayLaborer);
    take(&mut different, 3, Space::Fishing);
    take(&mut different, 0, Space::ReedBank);
    take(&mut different, 1, Space::ClayPit);
    take(&mut different, 2, Space::Copse);
    take(&mut different, 3, Space::Grove);
    assert_eq!(different.public.round, 2);

    take(&mut different, 0, Space::Forest);
    assert_eq!(
        owner_vegetables(&different),
        0,
        "the first wood use of the phase never triggers"
    );
    take(&mut different, 1, Space::GrainSeeds);
    take(&mut different, 2, Space::DayLaborer);
    take(&mut different, 3, Space::Fishing);
    take(&mut different, 0, Space::ClayPit);
    assert_eq!(
        owner_vegetables(&different),
        0,
        "a different good does not satisfy the same-good condition"
    );
}

#[test]
fn a161_counts_only_owner_history_and_grants_only_to_the_owner() {
    let mut game = new_game();
    take_action(&mut game, 0, play_occupation(CARD));
    take(&mut game, 1, Space::Forest);
    take(&mut game, 2, Space::GrainSeeds);
    take(&mut game, 3, Space::DayLaborer);
    take(&mut game, 0, Space::ReedBank);
    take(&mut game, 1, Space::Copse);
    take(&mut game, 2, Space::Fishing);
    take(&mut game, 3, Space::Grove);
    assert_eq!(game.public.round, 2);

    // Round 2: the owner's own wood history stays empty while an opponent
    // takes a wood accumulation; the owner then takes a second wood space.
    // Only the owner's own history may satisfy the condition.
    take(&mut game, 0, Space::Hollow);
    take(&mut game, 1, Space::Forest);
    take(&mut game, 2, Space::ClayPit);
    take(&mut game, 3, Space::Fishing);
    take(&mut game, 0, Space::Copse);
    assert_eq!(
        owner_vegetables(&game),
        0,
        "an opponent's same-good use is not part of the owner's history"
    );
    for player in game.public.players.iter().skip(1) {
        assert_eq!(player.supply.vegetable, 0, "A161 grants only to its owner");
    }
}

#[test]
fn a161_meeting_place_is_not_an_accumulation_space() {
    assert!(
        crate::vocab_ext_ops::accumulation_good_kind(Space::MeetingPlace, 4).is_none(),
        "Meeting Place sits outside the accumulation vocabulary"
    );

    // Current-space side: a food accumulation earlier in the same work phase,
    // then Meeting Place — the trigger must stay silent.
    let mut current = new_game();
    take_action(&mut current, 0, play_occupation(CARD));
    take(&mut current, 1, Space::GrainSeeds);
    take(&mut current, 2, Space::DayLaborer);
    take(&mut current, 3, Space::ReedBank);
    take(&mut current, 0, Space::ClayPit);
    take(&mut current, 1, Space::Forest);
    take(&mut current, 2, Space::Copse);
    take(&mut current, 3, Space::Grove);
    assert_eq!(current.public.round, 2);

    take(&mut current, 0, Space::Fishing);
    assert_eq!(
        owner_vegetables(&current),
        0,
        "the first food use of the phase never triggers"
    );
    take(&mut current, 1, Space::GrainSeeds);
    take(&mut current, 2, Space::DayLaborer);
    take(&mut current, 3, Space::ReedBank);
    take(&mut current, 0, Space::MeetingPlace);
    assert_eq!(
        owner_vegetables(&current),
        0,
        "Meeting Place is not an accumulation space use"
    );

    // Prior-side: Meeting Place first, then a food accumulation — a
    // Meeting Place use may not stand in as the prior same-good use.
    let mut prior = new_game();
    take_action(&mut prior, 0, play_occupation(CARD));
    take(&mut prior, 1, Space::GrainSeeds);
    take(&mut prior, 2, Space::DayLaborer);
    take(&mut prior, 3, Space::ReedBank);
    take(&mut prior, 0, Space::ClayPit);
    take(&mut prior, 1, Space::Forest);
    take(&mut prior, 2, Space::Copse);
    take(&mut prior, 3, Space::Grove);
    assert_eq!(prior.public.round, 2);

    take(&mut prior, 0, Space::MeetingPlace);
    take(&mut prior, 1, Space::GrainSeeds);
    take(&mut prior, 2, Space::DayLaborer);
    take(&mut prior, 3, Space::ReedBank);
    take(&mut prior, 0, Space::Fishing);
    assert_eq!(
        owner_vegetables(&prior),
        0,
        "a Meeting Place use is not a prior same-good accumulation"
    );
}

#[test]
fn a161_evaluation_path_uses_the_same_accumulation_classification() {
    let set = game_set();

    let mut player = Player::new(0, 0);
    player.played_cards.push(CARD.to_owned());
    player.work_phase_used_spaces.insert(Space::Fishing);
    let fishing_used = BTreeSet::from([Space::Fishing]);
    crate::cards::after_worker_if_used(&set, &mut player, Space::MeetingPlace, &fishing_used)
        .expect("the evaluation path succeeds");
    assert_eq!(
        player.supply.vegetable, 0,
        "Meeting Place must not satisfy the trigger"
    );

    let mut player = Player::new(0, 0);
    player.played_cards.push(CARD.to_owned());
    player.work_phase_used_spaces.insert(Space::Forest);
    crate::cards::after_worker_if_used(&set, &mut player, Space::Copse, &fishing_used)
        .expect("the evaluation path succeeds");
    assert_eq!(
        player.supply.vegetable, 1,
        "a real same-good accumulation pair still triggers"
    );
}
