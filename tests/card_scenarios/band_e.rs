//! Band E card scenario tests (E077, E028, E168).

use super::harness::Scenario;
use agricola_re_ai::cards::{card_set_for_game, CardKind};
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{
    Config, Game, Good, RoundCard, RoundSpaceAction, RoundSpaceGrantedAction, RoundSpacePayload,
    Space,
};
use agricola_re_ai::pending::{PendingKind, PendingResolution, Transition};

// ---------------------------------------------------------------------------
// E077 根掘り鍬 (Mattock): minor improvement, cost 1 wood, 0 points, no
// prerequisite. Whenever the owner obtains reed and/or stone from an action
// space, gain 1 additional clay.
// ---------------------------------------------------------------------------

#[test]
fn e077_play_cost_and_no_prerequisite() {
    // Rejected without 1 wood.
    let mut no_wood = Scenario::new(2);
    no_wood
        .set_good(0, Good::Wood, 0)
        .set_good(0, Good::Clay, 0)
        .give_hand_card(0, "E077");
    assert!(no_wood.play_minor("E077").is_err(), "E077 requires 1 wood");

    // Succeeds with 1 wood and 0 played occupations; stays in played_cards.
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 1)
        .set_good(0, Good::Clay, 0)
        .give_hand_card(0, "E077");
    s.play_minor("E077").expect("E077 plays with 1 wood");

    assert_eq!(s.good(0, Good::Wood), 0, "1 wood cost paid");
    assert_eq!(s.good(0, Good::Clay), 0, "playing E077 grants no clay");
    assert_eq!(s.player(0).card_points, 0, "E077 has 0 printed points");
    assert!(s.player(0).played_cards.iter().any(|id| id == "E077"));
    assert!(!s.hand(0).iter().any(|id| id == "E077"));
}

#[test]
fn e077_reed_bank_grants_one_clay() {
    // E077-reed-space: taking reed from ReedBank yields +1 clay per use.
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 1)
        .set_good(0, Good::Reed, 0)
        .set_good(0, Good::Clay, 0)
        .give_hand_card(0, "E077");
    s.play_minor("E077").expect("E077 plays");
    // Seat 1 takes a harmless space so turn returns to seat 0.
    s.must_apply(Space::Forest, Detail::None);

    let reed_on_space = *s
        .game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .expect("ReedBank should hold reed in round 1");
    assert!(reed_on_space >= 1);

    s.must_apply(Space::ReedBank, Detail::None);
    assert_eq!(s.good(0, Good::Reed), reed_on_space);
    assert_eq!(s.good(0, Good::Clay), 1);

    // Advance into round 2 so ReedBank refills naturally, then take reed again.
    s.finish_round();
    assert_eq!(s.game.public.round, 2);
    // Start player moved to seat 0 when seat 0 used MeetingPlace in round 1.
    assert_eq!(s.game.public.active_player, 0);
    let reed_before = s.good(0, Good::Reed);
    let round2_reed = *s
        .game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .expect("ReedBank should refill in round 2");
    assert!(round2_reed >= 1);

    s.must_apply(Space::ReedBank, Detail::None);
    assert_eq!(s.good(0, Good::Reed), reed_before + round2_reed);
    assert_eq!(s.good(0, Good::Clay), 2);
}

#[test]
fn e077_quarries_grant_one_clay() {
    // E077-stone-space: taking stone from WesternQuarry yields +1 clay.
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::WesternQuarry)
            .place_played_card(0, "E077")
            .set_good(0, Good::Stone, 0)
            .set_good(0, Good::Clay, 0);
        s.game.public.accumulations.insert(Space::WesternQuarry, 2);

        s.must_apply(Space::WesternQuarry, Detail::None);
        assert_eq!(s.good(0, Good::Stone), 2);
        assert_eq!(s.good(0, Good::Clay), 1);
    }

    // E077-stone-space: taking stone from EasternQuarry yields +1 clay.
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::EasternQuarry)
            .place_played_card(0, "E077")
            .set_good(0, Good::Stone, 0)
            .set_good(0, Good::Clay, 0);
        s.game.public.accumulations.insert(Space::EasternQuarry, 1);

        s.must_apply(Space::EasternQuarry, Detail::None);
        assert_eq!(s.good(0, Good::Stone), 1);
        assert_eq!(s.good(0, Good::Clay), 1);
    }
}

#[test]
fn e077_resource_market_grants_one_clay_across_player_counts() {
    // 2 players (additional action space enabled): stone + food -> +1 clay.
    {
        let mut game = Game::with_cards(
            Config {
                players: 2,
                seed: 42,
                additional_action_space_enabled: true,
            },
            card_set_for_game(2, true),
        )
        .expect("2p game setup with additional spaces");
        game.public.active_player = 0;
        game.public.start_player = 0;
        let mut s = Scenario { game };
        s.place_played_card(0, "E077")
            .set_good(0, Good::Stone, 0)
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Clay, 0);

        s.must_apply(Space::ResourceMarket, Detail::None);
        assert_eq!(s.good(0, Good::Stone), 1);
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Clay), 1);
    }

    // 3 players: MarketChoice(Reed) and MarketChoice(Stone) each grant +1 clay.
    for chosen in [Good::Reed, Good::Stone] {
        let mut s = Scenario::new(3);
        s.place_played_card(0, "E077")
            .set_good(0, Good::Reed, 0)
            .set_good(0, Good::Stone, 0)
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Clay, 0);

        s.must_apply(Space::ResourceMarket, Detail::MarketChoice(chosen));
        assert_eq!(s.good(0, chosen), 1);
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Clay), 1, "3p ResourceMarket {chosen:?}");
    }

    // 4 players: gets BOTH reed and stone in one action, but only 1 clay (not 2).
    {
        let mut s = Scenario::new(4);
        s.place_played_card(0, "E077")
            .set_good(0, Good::Reed, 0)
            .set_good(0, Good::Stone, 0)
            .set_good(0, Good::Food, 0)
            .set_good(0, Good::Clay, 0);

        s.must_apply(Space::ResourceMarket, Detail::None);
        assert_eq!(s.good(0, Good::Reed), 1);
        assert_eq!(s.good(0, Good::Stone), 1);
        assert_eq!(s.good(0, Good::Food), 1);
        assert_eq!(s.good(0, Good::Clay), 1, "4p ResourceMarket grants 1 clay");
    }
}

#[test]
fn e077_other_spaces_and_non_owner_do_not_grant_clay() {
    // E077-other-space: spaces without reed/stone grant no extra clay.
    for space in [
        Space::Forest,
        Space::Fishing,
        Space::DayLaborer,
        Space::GrainSeeds,
    ] {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "E077").set_good(0, Good::Clay, 0);
        s.must_apply(space, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 0, "{space:?} must not trigger E077");
    }

    // ClayPit gives only its accumulated clay, with no E077 bonus.
    {
        let mut s = Scenario::new(2);
        s.place_played_card(0, "E077").set_good(0, Good::Clay, 0);
        let pit_clay = *s
            .game
            .public
            .accumulations
            .get(&Space::ClayPit)
            .expect("ClayPit holds clay in round 1");
        s.must_apply(Space::ClayPit, Detail::None);
        assert_eq!(s.good(0, Good::Clay), pit_clay);
    }

    // VegetableSeeds grants no clay.
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::VegetableSeeds)
            .place_played_card(0, "E077")
            .set_good(0, Good::Clay, 0);
        s.must_apply(Space::VegetableSeeds, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 0);
    }

    // Non-owner using ReedBank or WesternQuarry grants no clay to owner or actor.
    {
        let mut s = Scenario::new(2);
        s.reveal_round_card(RoundCard::WesternQuarry)
            .place_played_card(0, "E077")
            .set_good(0, Good::Clay, 0)
            .set_good(1, Good::Clay, 0);
        s.game.public.accumulations.insert(Space::WesternQuarry, 1);

        // Seat 0 takes a non-trigger space, then seat 1 takes ReedBank.
        s.must_apply(Space::Forest, Detail::None);
        s.must_apply(Space::ReedBank, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 0);
        assert_eq!(s.good(1, Good::Clay), 0);

        // Seat 0 takes another non-trigger space, then seat 1 takes WesternQuarry.
        s.must_apply(Space::DayLaborer, Detail::None);
        s.must_apply(Space::WesternQuarry, Detail::None);
        assert_eq!(s.good(0, Good::Clay), 0);
        assert_eq!(s.good(1, Good::Clay), 0);
    }
}

// ---------------------------------------------------------------------------
// E168 見習い調教師 (Animal Tamer's Apprentice): occupation, no cost, 0 printed
// points. Printed text (data/bga-card-base-ledger.csv `card_text`, sourced from
// agricola.cloudfree.jp ?p=2585): 「各ラウンドのはじめに、家族のいない木/
// レンガ/石の部屋1つごとに、羊/猪 /牛1を得る。」 At each round start, gain 1
// sheep per empty WOODEN room, 1 wild boar per empty CLAY room and 1 cattle per
// empty STONE room. An empty room is a room with no family member in it, so the
// count is `rooms - family` for the house material the owner currently has.
// ---------------------------------------------------------------------------

/// Drive the real round-start dispatcher with an E168 holder at seat 0 and the
/// given house/family/room configuration plus the pasture the farmyard offers.
/// Returns the owner's animals.
fn e168_round_start(
    house: agricola_re_ai::model::House,
    rooms: usize,
    family: u8,
    pasture_cells: Vec<usize>,
    pet: Option<agricola_re_ai::model::Animal>,
) -> (u32, u32, u32) {
    use agricola_re_ai::card_events::dispatch_start_round;
    use agricola_re_ai::cards::{CardSet, CardState};
    use agricola_re_ai::model::{Animal, Player, Tile};
    let set = CardSet {
        definitions: agricola_re_ai::cards::verified_band_e_cards(),
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("E168".into());
    players[0].house = house;
    // An occupied pet slot keeps an otherwise homeless animal out of the
    // farmyard, which is what the discard case needs.
    players[0].pet = pet;
    players[0].family = family;
    for cell in players[0].farm.iter_mut() {
        cell.tile = Tile::Empty;
    }
    for cell in players[0].farm.iter_mut().take(rooms) {
        cell.tile = Tile::Room;
    }
    // Animals are only kept when the farmyard can house them, so every case
    // that expects a gain gives one pasture of `pasture_cells` cells
    // (2 animals per cell); the overflow beyond capacity is discarded, like
    // any other animal acquisition.
    if !pasture_cells.is_empty() {
        for &cell in &pasture_cells {
            players[0].farm[cell].tile = Tile::Pasture { id: 0 };
        }
        players[0]
            .fences
            .extend(agricola_re_ai::model::pasture_border(&pasture_cells));
        players[0].pastures.push(agricola_re_ai::model::Pasture {
            id: 0,
            cells: pasture_cells,
            animal: None,
            quantity: 0,
        });
    }
    let mut cards = CardState::default();
    let mut accumulations = std::collections::BTreeMap::new();
    let mut market = vec![];
    let mut well = std::collections::BTreeMap::new();
    let mut event_budget = 100;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let limits = std::collections::BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        4,
        &std::collections::BTreeSet::new(),
        &mut accumulations,
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .expect("round start dispatch");
    let p = &players[0];
    (
        p.animal_count(Animal::Sheep),
        p.animal_count(Animal::Boar),
        p.animal_count(Animal::Cattle),
    )
}

#[test]
fn e168_gains_one_sheep_per_empty_wooden_room() {
    use agricola_re_ai::model::House;
    // Wooden house, 4 rooms, 2 family -> 2 empty rooms -> 2 sheep, and one
    // pasture cell houses exactly 2 animals.
    assert_eq!(
        e168_round_start(House::Wood, 4, 2, vec![10], None),
        (2, 0, 0)
    );
    // A fully occupied house grants nothing.
    assert_eq!(
        e168_round_start(House::Wood, 4, 4, vec![10], None),
        (0, 0, 0)
    );
}

#[test]
fn e168_gains_boar_in_a_clay_house_and_cattle_in_a_stone_house() {
    use agricola_re_ai::model::House;
    // 3 boar need 2 pasture cells (2 animals per cell); 3 cattle need 2 cells.
    assert_eq!(
        e168_round_start(House::Clay, 4, 1, vec![10, 11], None),
        (0, 3, 0)
    );
    assert_eq!(
        e168_round_start(House::Stone, 5, 2, vec![10, 11], None),
        (0, 0, 3)
    );
}

#[test]
fn e168_discards_animals_the_farmyard_cannot_house() {
    use agricola_re_ai::model::{Animal, House};
    // 3 empty rooms but only one pasture cell (capacity 2) and a pet slot
    // already holding a sheep: 2 cattle are housed and the third is
    // discarded, never pocketed as a supply good. The pet sheep is still
    // counted by `animal_count`.
    assert_eq!(
        e168_round_start(House::Stone, 4, 1, vec![10], Some(Animal::Sheep)),
        (1, 0, 2)
    );
}

#[test]
fn e168_definition_matches_the_printed_card() {
    let card = agricola_re_ai::cards::verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E168")
        .expect("E168 definition");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![agricola_re_ai::cards::CardEffect::StartRoundGainAnimalPerEmptyRoom]
    );
}

// ---------------------------------------------------------------------------
// E028 しおり (Bookmark): minor improvement, cost 1 wood, 0 printed points, no
// prerequisite. Playing it marks the round space three rounds ahead; when that
// round starts the owner may play one occupation without paying the occupation
// cost (data/bga-card-base-ledger.csv `card_text`, sourced from
// agricola.cloudfree.jp ?p=2725; data/bga-card-specs/E028.json).
//
// The mark is a `Marker` reservation carrying the `FreeOccupation` granted
// action, so that round's start pauses on `PendingKind::RoundSpace` and the
// engine plays the chosen occupation with a zero Lessons fee.
// ---------------------------------------------------------------------------

/// Filler spaces in the order the tests use them. The first four only hand out
/// building materials, so a filler placement never changes anyone's food; the
/// two food spaces are last-resort fallbacks.
const E028_FILLER_SPACES: [Space; 6] = [
    Space::Forest,
    Space::ClayPit,
    Space::ReedBank,
    Space::GrainSeeds,
    Space::Fishing,
    Space::DayLaborer,
];

/// Whether `card_id` is in `cards`.
fn e028_has(cards: &[String], card_id: &str) -> bool {
    cards.iter().any(|id| id == card_id)
}

/// Sum of a per-player counter vector.
fn e028_total(counters: &[u8]) -> u32 {
    counters.iter().map(|&n| u32::from(n)).sum()
}

/// Place one worker for the active player on the first legal filler space and
/// return the transition it produced (a pause only when that placement opens
/// the next round).
fn e028_place_filler(s: &mut Scenario) -> Transition {
    for &space in &E028_FILLER_SPACES {
        if s.game.public.used.contains(&space) {
            continue;
        }
        if let Ok(transition) = s.apply_with_decisions(space, Detail::None) {
            return transition;
        }
    }
    panic!("no filler space in round {}", s.game.public.round);
}

/// One filler placement that must not pause.
fn e028_filler_step(s: &mut Scenario) {
    let transition = e028_place_filler(s);
    assert!(
        matches!(transition, Transition::Completed),
        "unexpected pause in round {}",
        s.game.public.round
    );
}

/// Finish the current round with filler placements and return the transition of
/// the placement that opens the next round.
fn e028_finish_round(s: &mut Scenario) -> Transition {
    let round = s.game.public.round;
    loop {
        let placed = e028_total(&s.game.public.workers_placed);
        let quota = e028_total(&s.game.public.work_quota);
        let transition = e028_place_filler(s);
        if placed + 1 == quota {
            return transition;
        }
        assert!(
            matches!(transition, Transition::Completed),
            "unexpected mid-round pause in round {round}"
        );
        assert_eq!(s.game.public.round, round, "the round advanced early");
    }
}

#[test]
fn e028_play_marks_the_round_three_ahead() {
    // The printed 1 wood is required.
    let mut no_wood = Scenario::new(2);
    no_wood.set_good(0, Good::Wood, 0);
    no_wood.give_hand_card(0, "E028");
    assert!(no_wood.play_minor("E028").is_err(), "needs 1 wood");

    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 1);
    s.give_hand_card(0, "E028");
    s.play_minor("E028").expect("E028 plays");
    assert_eq!(s.good(0, Good::Wood), 0, "1 wood cost paid");
    assert_eq!(s.player(0).card_points, 0, "0 printed points");
    assert!(e028_has(&s.player(0).played_cards, "E028"));
    assert!(!e028_has(s.hand(0), "E028"));

    // Round 1 + 3 = round 4, and only that round is marked.
    let deliveries = &s.player(0).round_space_deliveries;
    let marked: Vec<u8> = deliveries.keys().copied().collect();
    assert_eq!(marked, vec![4]);
    let entry = &deliveries.get(&4u8).expect("round 4 is marked")[0];
    assert_eq!(entry.card_id, "E028");
    assert_eq!(entry.payload, RoundSpacePayload::Marker);
    assert_eq!(
        entry.action,
        Some(RoundSpaceAction::ChooseAction {
            options: vec![RoundSpaceGrantedAction::FreeOccupation],
        })
    );
}

#[test]
fn e028_marker_past_the_last_round_is_dropped() {
    let mut s = Scenario::new(2);
    s.set_round(12);
    s.set_good(0, Good::Wood, 1);
    s.give_hand_card(0, "E028");
    s.play_minor("E028").expect("E028 plays");
    assert!(
        s.player(0).round_space_deliveries.is_empty(),
        "round 15 never starts, so nothing is reserved"
    );
}

#[test]
fn e028_round_start_plays_one_occupation_without_the_occupation_cost() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "E028");
    s.give_hand_card(0, "E168");
    s.place_played_card(0, "E117");
    s.set_good(0, Good::Wood, 1);
    s.play_minor("E028").expect("E028 plays");
    // E117 is already in front, so Lessons would charge 1 food; seat 0 has
    // none, so only the free play can put E168 on the table.
    s.set_good(0, Good::Food, 0);

    // Rounds 2 and 3 open without a decision: the mark is on round 4.
    for expected in [2u8, 3] {
        let transition = e028_finish_round(&mut s);
        assert!(
            matches!(transition, Transition::Completed),
            "no decision at the start of round {expected}"
        );
        assert_eq!(s.game.public.round, expected);
    }

    // The last placement of round 3 opens round 4, where the mark is due.
    let transition = e028_finish_round(&mut s);
    let Transition::Paused(pending) = transition else {
        panic!("expected the round-start decision");
    };
    assert_eq!(s.game.public.round, 4);
    assert_eq!(pending.player, 0);
    let PendingKind::RoundSpace { round, entries } = &pending.kind else {
        panic!("expected a round-space decision, got {:?}", pending.kind);
    };
    assert_eq!(*round, 4);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].card_id, "E028");
    assert_eq!(entries[0].payload, RoundSpacePayload::Marker);

    let food_before = s.good(0, Good::Food);
    let resolution = PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(Detail::PlayOccupation {
            card_id: "E168".to_owned(),
        }),
    };
    let resumed = s.resolve_pending(resolution).expect("resolves");
    assert!(matches!(resumed, Transition::Completed));
    assert!(e028_has(&s.player(0).played_cards, "E168"));
    assert!(!e028_has(s.hand(0), "E168"));
    assert_eq!(
        s.good(0, Good::Food),
        food_before,
        "the free play charges no Lessons fee"
    );
    let deliveries = &s.player(0).round_space_deliveries;
    assert!(!deliveries.contains_key(&4u8), "the mark is consumed");

    // Control: the same occupation through Lessons is refused with 0 food.
    let mut control = Scenario::new(2);
    control.give_hand_card(0, "E168");
    control.place_played_card(0, "E117");
    control.set_good(0, Good::Food, 0);
    assert!(
        control.play_occupation("E168").is_err(),
        "Lessons charges 1 food once an occupation is in front"
    );
}

#[test]
fn e028_round_start_decline_leaves_the_hand_untouched() {
    let mut s = Scenario::new(2);
    s.give_hand_card(0, "E028");
    s.give_hand_card(0, "E168");
    s.set_good(0, Good::Wood, 1);
    s.play_minor("E028").expect("E028 plays");

    for expected in [2u8, 3] {
        let transition = e028_finish_round(&mut s);
        assert!(matches!(transition, Transition::Completed));
        assert_eq!(s.game.public.round, expected);
    }
    let transition = e028_finish_round(&mut s);
    assert!(matches!(transition, Transition::Paused(_)));
    assert_eq!(s.game.public.round, 4);

    let played_before = s.player(0).played_cards.clone();
    let food_before = s.good(0, Good::Food);
    let resolution = PendingResolution::RoundSpace {
        entry: 0,
        detail: None,
    };
    let resumed = s.resolve_pending(resolution).expect("resolves");
    assert!(matches!(resumed, Transition::Completed));
    assert!(
        e028_has(s.hand(0), "E168"),
        "declining keeps the occupation in hand"
    );
    assert_eq!(s.player(0).played_cards, played_before);
    assert_eq!(s.good(0, Good::Food), food_before);
    let deliveries = &s.player(0).round_space_deliveries;
    assert!(!deliveries.contains_key(&4u8));
}

#[test]
fn e028_free_occupation_decision_survives_replay() {
    // A fully recorded two-player game with fixed hands: every state change
    // below is a real action, so the event log replays to the same state.
    let card_set = card_set_for_game(2, true);
    let occupations: Vec<String> = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .filter(|id| id != "E117" && id != "E168")
        .collect();
    let minors: Vec<String> = card_set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .filter(|id| id != "E028")
        .collect();
    assert!(
        occupations.len() >= 12 && minors.len() >= 13,
        "the pool must hold enough cards for two seven-card hands"
    );
    let mut hand0 = vec!["E117".to_owned(), "E168".to_owned()];
    hand0.extend(occupations[..5].iter().cloned());
    hand0.push("E028".to_owned());
    hand0.extend(minors[..6].iter().cloned());
    let mut hand1 = occupations[5..12].to_vec();
    hand1.extend(minors[6..13].iter().cloned());
    let hands = vec![hand0, hand1];
    let config = Config {
        players: 2,
        seed: 7,
        additional_action_space_enabled: false,
    };
    let game = Game::with_cards_and_hands_with_start_player(
        config.clone(),
        card_set.clone(),
        hands.clone(),
        0,
    )
    .expect("fixed-hand game");
    let mut s = Scenario { game };

    // Round 1: seat 0 takes wood, then plays E117 as its first occupation.
    assert_eq!(s.game.public.active_player, 0);
    s.must_apply(Space::Forest, Detail::None);
    e028_filler_step(&mut s);
    s.must_apply(
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "E117".to_owned(),
        },
    );
    e028_filler_step(&mut s);
    assert_eq!(s.game.public.round, 2);

    // Round 2: seat 0 plays E028, marking round 5.
    assert_eq!(s.game.public.active_player, 0);
    s.must_apply(
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E028".to_owned(),
        },
    );
    let deliveries = &s.player(0).round_space_deliveries;
    assert!(deliveries.contains_key(&5u8));
    e028_filler_step(&mut s);
    e028_filler_step(&mut s);
    e028_filler_step(&mut s);
    assert_eq!(s.game.public.round, 3);

    // Round 3 opens without a decision.
    let transition = e028_finish_round(&mut s);
    assert!(matches!(transition, Transition::Completed));
    assert_eq!(s.game.public.round, 4);

    // The round-4 harvest feeds seat 0's two family members with its two food,
    // then round 5 opens and the mark is due.
    let transition = e028_finish_round(&mut s);
    let Transition::Paused(pending) = transition else {
        panic!("expected the round-start decision");
    };
    assert_eq!(s.game.public.round, 5);
    assert_eq!(pending.player, 0);
    let food_before = s.good(0, Good::Food);
    assert_eq!(food_before, 0);
    let resolution = PendingResolution::RoundSpace {
        entry: 0,
        detail: Some(Detail::PlayOccupation {
            card_id: "E168".to_owned(),
        }),
    };
    let resumed = s.resolve_pending(resolution).expect("resolves");
    assert!(matches!(resumed, Transition::Completed));
    assert!(e028_has(&s.player(0).played_cards, "E168"));
    assert_eq!(s.good(0, Good::Food), food_before);

    let replay = Game::replay_with_setup_and_start_player(
        config,
        card_set,
        Some(hands),
        Some(0),
        &s.game.log.events,
    )
    .expect("the recorded game replays");
    assert_eq!(replay.public, s.game.public);
    assert_eq!(replay.integrity_hash(), s.game.integrity_hash());
}
