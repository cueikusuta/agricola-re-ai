//! D023 開拓者の魂 (Pioneering Spirit) scenario tests.
//!
//! The played card is an action space only its owner may use, and only while the
//! printed round band covers it: rounds 3-5 provide a Renovation action, rounds
//! 6-8 provide exactly one of vegetable / wild boar / cattle. Rounds 1-2 give no
//! action at all, and from round 9 on the space is gone again.
//!
//! The tests drive the shared transactional API (`available_spaces`,
//! `legal_spaces`, `validate_action`, `apply`) rather than the AI candidate
//! generator alone, so they also pin the "rejection changes nothing" contract.

use agricola_re_ai::cards::{
    verified_band_b_cards, verified_band_d_cards, verified_basic_card_set, CardDefinition,
    CardKind, CardSet,
};
use agricola_re_ai::engine::{Action, Detail};
use agricola_re_ai::model::{Animal, Config, Good, House, Improvement, Space};
use agricola_re_ai::Game;

/// The verified two-player basic set plus D023 開拓者の魂 itself, and — only for
/// the fixtures that need them — one specific band card named by the caller.
/// Keeping the pool this small also keeps the whole-game fixture free of
/// unrelated card play.
fn definitions_with(extra_band_cards: &[&str]) -> Vec<CardDefinition> {
    let mut definitions = verified_basic_card_set(2)
        .expect("base two-player set")
        .definitions;
    let mut candidates = verified_band_d_cards()
        .into_iter()
        .filter(|c| c.id == "D023")
        .collect::<Vec<_>>();
    candidates.extend(
        verified_band_b_cards()
            .into_iter()
            .filter(|c| extra_band_cards.contains(&c.id.as_str())),
    );
    for card in candidates {
        if !definitions.iter().any(|d| d.id == card.id) {
            definitions.push(card);
        }
    }
    definitions
}

/// A two-player table with D023 in the first seat's hand. Both hands are
/// filled to the table rule's seven occupations plus seven minor improvements.
fn game_with_d023() -> Game {
    game_with_d023_and(&[])
}

/// The same table with the named band cards added to the pool.
fn game_with_d023_and(extra_band_cards: &[&str]) -> Game {
    let definitions = definitions_with(extra_band_cards);
    let first_seat = ["D023"];
    let mut hand0: Vec<String> = first_seat.iter().map(|id| (*id).to_string()).collect();
    let mut occ0 = 0usize;
    let mut min0 = hand0.len();
    let mut hand1: Vec<String> = Vec::new();
    let (mut occ1, mut min1) = (0usize, 0usize);
    for def in &definitions {
        if first_seat.contains(&def.id.as_str()) {
            continue;
        }
        match def.kind {
            CardKind::Occupation if occ0 < 7 => {
                hand0.push(def.id.clone());
                occ0 += 1;
            }
            CardKind::Occupation if occ1 < 7 => {
                hand1.push(def.id.clone());
                occ1 += 1;
            }
            CardKind::MinorImprovement if min0 < 7 => {
                hand0.push(def.id.clone());
                min0 += 1;
            }
            CardKind::MinorImprovement if min1 < 7 => {
                hand1.push(def.id.clone());
                min1 += 1;
            }
            _ => {}
        }
    }
    Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 42,
            ..Config::default()
        },
        CardSet { definitions },
        vec![hand0, hand1],
    )
    .expect("new game with D023 in hand")
}

/// Advance to `round` and hand the turn to seat 0.
fn game_at_round(round: u8) -> Game {
    game_at_round_with(round, &[])
}

/// Advance to `round` on a table that also holds the named band cards.
fn game_at_round_with(round: u8, extra_band_cards: &[&str]) -> Game {
    let mut g = game_with_d023_and(extra_band_cards);
    while g.public.round < round {
        g.start_round().expect("advance round");
    }
    assert_eq!(g.public.round, round);
    g.public.active_player = 0;
    g.public.start_player = 0;
    g
}

/// Put a card in front of `player` without modelling the play action itself.
/// The card leaves every other zone (hands and the undealt pile), so each card
/// stays in exactly one zone — the engine's own location invariant; the
/// fixtures only need the played face.
fn mark_played(g: &mut Game, player: usize, card_id: &str) {
    for hand in &mut g.cards.hands {
        hand.retain(|id| id != card_id);
    }
    g.cards.undealt.retain(|id| id != card_id);
    g.public.players[player]
        .played_cards
        .push(card_id.to_string());
}

/// D023 in front of `player`.
fn give_played_card(g: &mut Game, player: usize) {
    mark_played(g, player, "D023");
}

fn renovate_detail() -> Detail {
    Detail::Renovate {
        bonus_improvement: None,
        instant_bake: 0,
        pastures: vec![],
    }
}

fn gain_detail(good: Option<Good>, animal: Option<Animal>) -> Detail {
    Detail::PioneeringSpiritGain { good, animal }
}

/// A wooden two-room house that can pay the clay-to-clay renovation.
fn make_renovation_affordable(g: &mut Game, player: usize) {
    g.public.players[player].house = House::Wood;
    g.public.players[player].supply.clay = 5;
    g.public.players[player].supply.reed = 2;
}

#[test]
fn d023_is_a_free_minor_improvement_in_the_band_d_set() {
    let set = CardSet {
        definitions: verified_band_d_cards(),
    };
    let card = set.definition("D023").expect("D023 is defined");
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert!(card.cost.is_empty(), "the card costs nothing");
    assert_eq!(card.points, 0);
}

#[test]
fn d023_is_not_part_of_the_two_player_basic_preset() {
    let preset = verified_basic_card_set(2).expect("base two-player set");
    assert!(
        preset.definition("D023").is_none(),
        "D023 belongs to the D deck, not to the basic preset"
    );
}

#[test]
fn playing_the_card_is_free_and_enables_the_space_from_round_three() {
    let mut g = game_at_round(1);
    let hand_len = g.cards.hands[0].len();
    let action = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D023".into(),
        },
    };
    g.validate_action(&action).expect("D023 costs nothing");
    g.apply(action).expect("play D023");
    assert_eq!(g.cards.hands[0].len(), hand_len - 1);
    assert!(
        g.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "D023"),
        "the played card is in the owner's played area"
    );
    assert!(
        !g.available_spaces().contains(&Space::PioneeringSpirit),
        "round 1 is before the printed bands"
    );
    while g.public.round < 3 {
        g.start_round().expect("advance round");
    }
    g.public.active_player = 0;
    assert!(
        g.available_spaces().contains(&Space::PioneeringSpirit),
        "the space opens in round 3"
    );
}

/// One complete game with D023 in the deck, driven by the production AI loop.
/// The loop takes the space whenever it is the best candidate, so this also
/// exercises the engine path end to end; D023 is only ever in its owner's pool.
#[test]
fn a_full_ai_game_with_d023_finishes_and_stays_valid() {
    use agricola_re_ai::policy::{play_to_end, GreedyPolicy, SimpleDetails};
    let mut game = game_with_d023();
    play_to_end(&mut game, &GreedyPolicy, &SimpleDetails).expect("a full game finishes");
    assert!(game.public.finished);
    assert!(
        game.validate().is_ok(),
        "the finished game must satisfy every public invariant"
    );
}

#[test]
fn the_space_is_never_offered_before_the_card_is_played() {
    let mut g = game_at_round(4);
    assert!(!g.available_spaces().contains(&Space::PioneeringSpirit));
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: renovate_detail(),
    };
    let before = g.state_hash();
    let error = g
        .validate_action(&action)
        .expect_err("a card that was never played opens no space");
    assert!(error.contains("illegal space"), "unexpected error: {error}");
    assert!(g.apply(action).is_err());
    assert_eq!(g.state_hash(), before, "a rejected action changes nothing");
}

#[test]
fn rounds_one_and_two_have_no_action() {
    for round in [1u8, 2] {
        let mut g = game_at_round(round);
        give_played_card(&mut g, 0);
        assert!(
            !g.available_spaces().contains(&Space::PioneeringSpirit),
            "round {round} is outside the printed bands"
        );
        assert!(!g.legal_spaces().contains(&Space::PioneeringSpirit));
        // The space exists, but the round gate refuses every action on it.
        let action = Action {
            space: Space::PioneeringSpirit,
            detail: gain_detail(Some(Good::Vegetable), None),
        };
        let before = g.state_hash();
        let error = g
            .validate_action(&action)
            .expect_err("round {round} has no action on the card");
        assert!(error.contains("illegal space"), "unexpected error: {error}");
        assert!(g.apply(action).is_err());
        assert_eq!(g.state_hash(), before);
    }
}

#[test]
fn rounds_three_to_five_offer_a_normal_cost_renovation() {
    // Round 3 is the lower bound of the renovation band.
    let mut g = game_at_round(3);
    give_played_card(&mut g, 0);
    make_renovation_affordable(&mut g, 0);
    assert!(g.available_spaces().contains(&Space::PioneeringSpirit));
    assert!(g.legal_spaces().contains(&Space::PioneeringSpirit));
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: renovate_detail(),
    };
    g.validate_action(&action)
        .expect("the rounds 3-5 renovation is legal");
    g.apply(action).expect("the renovation is applied");
    assert_eq!(g.public.players[0].house, House::Clay);
    assert_eq!(g.public.players[0].supply.clay, 3, "2 clay was paid");
    assert_eq!(g.public.players[0].supply.reed, 1, "1 reed was paid");
}

#[test]
fn the_renovation_band_reaches_round_five_and_stops_there() {
    let mut g = game_at_round(5);
    give_played_card(&mut g, 0);
    make_renovation_affordable(&mut g, 0);
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: renovate_detail(),
    };
    g.validate_action(&action).expect("round 5 still renovates");
}

#[test]
fn the_round_three_to_five_renovation_rejects_fences_and_a_bonus_improvement() {
    let mut g = game_at_round(4);
    give_played_card(&mut g, 0);
    make_renovation_affordable(&mut g, 0);
    for detail in [
        Detail::Renovate {
            bonus_improvement: Some(Improvement::Fireplace2),
            instant_bake: 0,
            pastures: vec![],
        },
        Detail::Renovate {
            bonus_improvement: None,
            instant_bake: 0,
            pastures: vec![vec![1, 2]],
        },
    ] {
        let action = Action {
            space: Space::PioneeringSpirit,
            detail,
        };
        let before = g.state_hash();
        g.validate_action(&action)
            .expect_err("the card grants a plain renovation only");
        assert!(g.apply(action).is_err());
        assert_eq!(g.state_hash(), before);
    }
}

#[test]
fn the_renovation_is_not_a_candidate_when_it_cannot_be_paid() {
    let mut g = game_at_round(4);
    give_played_card(&mut g, 0);
    g.public.players[0].house = House::Wood;
    g.public.players[0].supply.clay = 0;
    g.public.players[0].supply.reed = 0;
    assert!(
        g.available_spaces().contains(&Space::PioneeringSpirit),
        "the space itself is structurally available"
    );
    assert!(
        !g.legal_spaces().contains(&Space::PioneeringSpirit),
        "an unaffordable renovation is not an AI candidate"
    );
}

#[test]
fn b033_mantlepiece_blocks_the_private_renovation() {
    let mut g = game_at_round_with(4, &["B033"]);
    give_played_card(&mut g, 0);
    mark_played(&mut g, 0, "B033");
    // B033 requires a clay or stone house, so the fixture renovates clay to
    // stone instead of wood to clay.
    g.public.players[0].house = House::Clay;
    g.public.players[0].supply.stone = 5;
    g.public.players[0].supply.reed = 2;
    assert!(
        !g.legal_spaces().contains(&Space::PioneeringSpirit),
        "the renovation is forbidden, so the space is no AI candidate"
    );
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: renovate_detail(),
    };
    let before = g.state_hash();
    let error = g
        .validate_action(&action)
        .expect_err("Mantlepiece forbids every renovation");
    assert!(error.contains("Mantlepiece"), "unexpected error: {error}");
    assert!(g.apply(action).is_err());
    assert_eq!(g.state_hash(), before);
}

#[test]
fn the_renovation_stops_at_the_stone_house() {
    let mut g = game_at_round(5);
    give_played_card(&mut g, 0);
    g.public.players[0].house = House::Stone;
    g.public.players[0].supply.stone = 5;
    g.public.players[0].supply.reed = 2;
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: renovate_detail(),
    };
    let before = g.state_hash();
    let error = g.validate_action(&action).expect_err("stone is final");
    assert!(error.contains("final house"), "unexpected error: {error}");
    assert_eq!(g.state_hash(), before);
}

#[test]
fn round_six_is_the_lower_bound_of_the_goods_band() {
    let mut g = game_at_round(6);
    give_played_card(&mut g, 0);
    assert!(g.available_spaces().contains(&Space::PioneeringSpirit));
    let vegetable = Action {
        space: Space::PioneeringSpirit,
        detail: gain_detail(Some(Good::Vegetable), None),
    };
    g.validate_action(&vegetable)
        .expect("one vegetable is legal");
    let before = g.public.players[0].supply.vegetable;
    g.apply(vegetable).expect("apply the vegetable gain");
    assert_eq!(g.public.players[0].supply.vegetable, before + 1);
}

#[test]
fn the_rounds_six_to_eight_choice_rejects_any_other_shape() {
    let mut g = game_at_round(7);
    give_played_card(&mut g, 0);
    for detail in [
        gain_detail(Some(Good::Vegetable), Some(Animal::Cattle)),
        gain_detail(None, None),
        gain_detail(Some(Good::Grain), None),
    ] {
        let action = Action {
            space: Space::PioneeringSpirit,
            detail,
        };
        let before = g.state_hash();
        g.validate_action(&action)
            .expect_err("exactly one printed good may be taken");
        assert!(g.apply(action).is_err());
        assert_eq!(g.state_hash(), before);
    }
}

#[test]
fn round_six_no_longer_offers_the_renovation_shape() {
    // Round 6 is the first round of the goods band, so the very shape that was
    // legal in round 5 must now be rejected — and rejected without a change.
    let mut g = game_at_round(6);
    give_played_card(&mut g, 0);
    make_renovation_affordable(&mut g, 0);
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: renovate_detail(),
    };
    let before = g.state_hash();
    let error = g
        .validate_action(&action)
        .expect_err("round 6 takes a good, not a renovation");
    assert!(error.contains("gain details"), "unexpected error: {error}");
    assert!(g.apply(action).is_err());
    assert_eq!(g.state_hash(), before);
    assert_eq!(g.public.players[0].house, House::Wood);
}

#[test]
fn the_rounds_three_to_five_band_rejects_the_goods_shape() {
    let mut g = game_at_round(5);
    give_played_card(&mut g, 0);
    let vegetables = g.public.players[0].supply.vegetable;
    let before = g.state_hash();
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: gain_detail(Some(Good::Vegetable), None),
    };
    let error = g
        .validate_action(&action)
        .expect_err("round 5 renovates, it does not hand out goods");
    assert!(
        error.contains("renovation details"),
        "unexpected error: {error}"
    );
    assert!(g.apply(action).is_err());
    assert_eq!(g.state_hash(), before);
    assert_eq!(g.public.players[0].supply.vegetable, vegetables);
}

#[test]
fn the_default_ai_detail_for_the_private_space_is_always_legal() {
    // The production detail policy must never propose a shape the engine
    // rejects for this space: rounds 3-5 renovate, rounds 6-8 take a good.
    use agricola_re_ai::policy::{DetailPolicy, SimpleDetails};
    for round in [3u8, 5, 6, 8] {
        let mut g = game_at_round(round);
        give_played_card(&mut g, 0);
        make_renovation_affordable(&mut g, 0);
        let obs = g.observation(0).expect("observation");
        let action = SimpleDetails
            .produce(&obs, Space::PioneeringSpirit)
            .expect("the default policy proposes an action");
        assert_eq!(action.space, Space::PioneeringSpirit);
        g.validate_action(&action)
            .unwrap_or_else(|e| panic!("round {round} proposal rejected: {e}"));
        g.apply(action)
            .unwrap_or_else(|e| panic!("round {round} proposal failed: {e}"));
    }
}

#[test]
fn a_cattle_from_the_private_space_lands_on_the_farm() {
    let mut g = game_at_round(8);
    give_played_card(&mut g, 0);
    // The starting farm has no pasture, but the pet slot already takes the
    // single animal, so no extra capacity is needed for this fixture.
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: gain_detail(None, Some(Animal::Cattle)),
    };
    g.validate_action(&action).expect("one cattle is legal");
    g.apply(action).expect("apply the cattle gain");
    assert_eq!(g.public.players[0].animal_count(Animal::Cattle), 1);
}

#[test]
fn from_round_nine_on_the_space_is_gone() {
    let mut g = game_at_round(9);
    give_played_card(&mut g, 0);
    assert!(
        !g.available_spaces().contains(&Space::PioneeringSpirit),
        "the printed bands end in round 8"
    );
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: gain_detail(Some(Good::Vegetable), None),
    };
    let before = g.state_hash();
    let error = g
        .validate_action(&action)
        .expect_err("round 9 offers no action on the card");
    assert!(error.contains("illegal space"), "unexpected error: {error}");
    assert_eq!(g.state_hash(), before);
}

#[test]
fn only_the_owner_may_use_the_space() {
    let mut g = game_at_round(6);
    give_played_card(&mut g, 0);
    // Seat 1 takes the turn; the space is private to seat 0.
    g.public.active_player = 1;
    assert!(
        !g.available_spaces().contains(&Space::PioneeringSpirit),
        "a private space is never offered to another player"
    );
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: gain_detail(Some(Good::Vegetable), None),
    };
    let before = g.state_hash();
    let error = g
        .validate_action(&action)
        .expect_err("another player may not use the card's space");
    assert!(error.contains("illegal space"), "unexpected error: {error}");
    assert_eq!(g.state_hash(), before);
}

#[test]
fn the_space_stores_nothing() {
    assert!(
        Space::PioneeringSpirit.accumulation_for(2).is_none(),
        "the card's space stores nothing, so it is not an accumulating space"
    );
    assert!(Space::PioneeringSpirit.accumulation_for(4).is_none());
}

#[test]
fn the_private_space_never_becomes_the_bassinet_target() {
    // A025 乳母車 shares "the first non-accumulating space another player used
    // alone" this round. The card's space is the owner's alone, so it must
    // never be recorded as that first shared space: doing so would burn the
    // Bassinet of every player in the round it was used.
    let mut g = game_at_round(6);
    give_played_card(&mut g, 0);
    mark_played(&mut g, 1, "A025");
    let action = Action {
        space: Space::PioneeringSpirit,
        detail: gain_detail(Some(Good::Vegetable), None),
    };
    g.apply(action).expect("the owner uses the private space");
    assert!(
        g.public.used.contains(&Space::PioneeringSpirit),
        "the placement is recorded in the used set"
    );
    assert_eq!(
        g.public.first_non_accum_space_used, None,
        "a private space must not become the round's shared first space"
    );
    assert_eq!(
        g.public.space_occupant_owner.get(&Space::PioneeringSpirit),
        Some(&0),
        "the placement still records the owner as the occupant"
    );
}

#[test]
fn a_game_with_the_played_card_survives_a_save_and_replay() {
    // The played card lives in `PublicState` and the private space is derived
    // from it, so no new save field or hash version is involved: a game where
    // D023 was really played reloads by replaying its own log into the
    // identical state, and the reloaded game re-derives the round window.
    let mut g = game_at_round(1);
    let owner = 0;
    let action = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "D023".into(),
        },
    };
    g.validate_action(&action).expect("the card is playable");
    g.apply(action).expect("play D023");
    let json = g.save_json().expect("serialize");
    let mut restored = Game::load_json(&json).expect("deserialize and replay the log");
    assert_eq!(restored.state_hash(), g.state_hash());
    assert!(
        restored.public.players[owner]
            .played_cards
            .iter()
            .any(|id| id == "D023"),
        "the played card is still in the owner's played area"
    );
    assert!(
        !restored
            .available_spaces()
            .contains(&Space::PioneeringSpirit),
        "round 1 is still outside the printed bands after the reload"
    );
    while restored.public.round < 4 {
        restored.start_round().expect("advance round");
    }
    restored.public.active_player = owner;
    assert!(
        restored
            .available_spaces()
            .contains(&Space::PioneeringSpirit),
        "the reloaded game derives the space from the played card again"
    );
}
