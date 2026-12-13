//! Band E card scenario tests (E077, E124).

use super::harness::Scenario;
use agricola_re_ai::cards::card_set_for_game;
use agricola_re_ai::engine::Detail;
use agricola_re_ai::model::{Config, Game, Good, RoundCard, Space};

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
// E124 市長候補者 (Mayor Candidate): occupation, no cost, 0 printed points.
// On play gain 2 wood and 2 stone; at scoring -1 point per wood and per stone
// left in the owner's supply. Printed card (agricola.cloudfree.jp ?p=2629) and
// data/bga-card-specs/E124.json agree. Ported from PR #506.
// ---------------------------------------------------------------------------

#[test]
fn e124_on_play_grants_two_wood_and_two_stone() {
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0)
        .set_good(0, Good::Stone, 0)
        .set_good(0, Good::Food, 5)
        .give_hand_card(0, "E124");
    s.play_occupation("E124").expect("E124 plays");

    assert_eq!(s.good(0, Good::Wood), 2, "on play: +2 wood");
    assert_eq!(s.good(0, Good::Stone), 2, "on play: +2 stone");
    assert_eq!(s.player(0).card_points, 0, "E124 prints no points");
    assert!(s.player(0).played_cards.iter().any(|id| id == "E124"));
    assert!(!s.hand(0).iter().any(|id| id == "E124"));
}

#[test]
fn e124_scoring_penalizes_each_wood_and_stone_in_supply() {
    let stock = |s: &mut Scenario| {
        s.set_good(0, Good::Wood, 3)
            .set_good(0, Good::Stone, 2)
            .set_good(0, Good::Reed, 4)
            .set_good(0, Good::Clay, 2);
    };

    let mut with = Scenario::new(2);
    with.place_played_card(0, "E124");
    stock(&mut with);
    let score = with.score(0);

    let mut without = Scenario::new(2);
    stock(&mut without);
    let baseline = without.score(0);

    assert_eq!(
        score.categories["card_bonus"], -5,
        "3 wood + 2 stone -> -5 (reed and clay are never penalized)"
    );
    assert_eq!(score.total, baseline.total - 5);
}

#[test]
fn e124_scoring_zero_when_no_wood_or_stone_remains() {
    let mut s = Scenario::new(2);
    s.place_played_card(0, "E124");
    s.set_good(0, Good::Wood, 0)
        .set_good(0, Good::Stone, 0)
        .set_good(0, Good::Reed, 6)
        .set_good(0, Good::Clay, 6);
    assert_eq!(s.score(0).categories["card_bonus"], 0);
}

#[test]
fn e124_played_card_penalizes_the_goods_it_grants() {
    // The card's own 2 wood + 2 stone stay in the stock: -4 at scoring.
    let mut s = Scenario::new(2);
    s.set_good(0, Good::Wood, 0)
        .set_good(0, Good::Stone, 0)
        .set_good(0, Good::Food, 5)
        .give_hand_card(0, "E124");
    s.play_occupation("E124").expect("E124 plays");
    assert_eq!(s.score(0).categories["card_bonus"], -4);
}

#[test]
fn e124_is_registered_and_stays_in_the_experimental_pool() {
    let registered = agricola_re_ai::cards::card_definition("E124");
    let card = registered.expect("E124 must be registered in main");
    assert_eq!(card.kind, agricola_re_ai::cards::CardKind::Occupation);
    assert_eq!(card.points, 0);
    assert!(card.cost.is_empty());

    let experimental = card_set_for_game(2, true);
    assert!(
        experimental.definition("E124").is_some(),
        "E124 joins the experimental pool"
    );
    let official = card_set_for_game(2, false);
    assert!(
        official.definition("E124").is_none(),
        "the built-in review is fail-closed, so E124 stays out of the official pool"
    );
}
