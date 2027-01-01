use super::*;
use crate::cards::{
    verified_band_b_counter_cards, verified_band_c_counter_cards, verified_band_d_counter_cards,
    verified_band_e_counter_cards, CardDefinition, CardKind, PostPlayDestination,
};
use crate::model::PublicState;

struct CounterCtx {
    cards: crate::cards::CardState,
    players: Vec<Player>,
    public: PublicState,
    budget: u32,
    uses: BTreeMap<String, u32>,
    /// The production engine threads one `PublicState::card_uses_game` map
    /// through every action of a game, so once-per-game latches persist across
    /// worker actions. The fixture mirrors that instead of handing each
    /// dispatch a fresh map.
    uses_game: BTreeMap<String, u32>,
    limits: BTreeMap<String, u32>,
}

impl CounterCtx {
    fn new(played: &[&str]) -> Self {
        let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
        players[0].played_cards = played.iter().map(|s| s.to_string()).collect();
        let game = crate::model::Game::new(crate::model::Config::default());
        Self {
            cards: crate::cards::CardState::default(),
            players,
            public: game.public,
            budget: 100,
            uses: BTreeMap::new(),
            uses_game: BTreeMap::new(),
            limits: BTreeMap::new(),
        }
    }
}

fn counter_set() -> CardSet {
    let mut definitions = Vec::new();
    definitions.extend(verified_band_b_counter_cards());
    definitions.extend(verified_band_c_counter_cards());
    definitions.extend(verified_band_d_counter_cards());
    definitions.extend(verified_band_e_counter_cards());
    definitions.push(CardDefinition {
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
        id: "FILLER_OCC".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
    });
    definitions.push(CardDefinition {
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
        id: "FILLER_OCC_2".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
    });
    definitions.push(CardDefinition {
        post_play: PostPlayDestination::PlayedArea,
        use_limit: None,
        id: "FILLER_MINOR".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
    });
    CardSet { definitions }
}

fn counter_ctx(played: &[&str]) -> CounterCtx {
    CounterCtx::new(played)
}

/// Run one worker action for the CounterCtx player through the production dispatcher.
fn worker_action(
    c: &mut CounterCtx,
    space: Space,
    detail: Option<crate::engine::Detail>,
    round: u8,
) {
    worker_action_as(c, 0, space, detail, round);
}

/// Run one worker action for `actor` through the production dispatcher.
/// `resolve_phase` walks only `ctx.player` (= the actor's) played cards, so
/// dispatching as a different seat is how owner-only boundaries are exercised.
fn worker_action_as(
    c: &mut CounterCtx,
    actor: usize,
    space: Space,
    detail: Option<crate::engine::Detail>,
    round: u8,
) {
    let set = counter_set();
    let mut market: Vec<crate::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let mut acc = BTreeMap::new();
    let animal_acc = BTreeMap::new();
    let mut well_food_schedule = BTreeMap::new();
    dispatch_after_worker_with_accumulations(
        &set,
        actor,
        space,
        detail,
        &mut c.cards,
        &mut c.players,
        &mut c.public.card_accumulations,
        &mut market,
        &mut delayed_well,
        round,
        0,
        &std::collections::BTreeSet::new(),
        &mut acc,
        &animal_acc,
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        false,
        &mut well_food_schedule,
    )
    .unwrap();
}

/// Seed the card's counter ledger for the CounterCtx player.
fn seed_counter(c: &mut CounterCtx, card_id: &str, good: Good, amount: u32) {
    c.public
        .card_accumulations
        .entry(0)
        .or_default()
        .entry(card_id.to_string())
        .or_default()
        .insert(good, amount);
}

/// Read the card's counter ledger for the CounterCtx player.
fn counter_of(c: &CounterCtx, card_id: &str, good: Good) -> u32 {
    c.public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get(card_id))
        .and_then(|goods| goods.get(&good))
        .copied()
        .unwrap_or(0)
}

/// On-play the card the way dispatch_play does (Before phase + after-play scan).
fn play_card(c: &mut CounterCtx, card_id: &str) {
    let set = counter_set();
    c.players[0].played_cards.push(card_id.to_string());
    let mut market: Vec<crate::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    dispatch_play_with_accumulations(
        &set,
        0,
        card_id,
        0,
        &mut c.cards,
        &mut c.players,
        &mut c.public.card_accumulations,
        &mut market,
        &mut delayed_well,
        1,
        &std::collections::BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
}

/// Run the improvement-purchase (clay construction) dispatch for the CounterCtx player.
fn improvement_purchase(
    c: &mut CounterCtx,
    improvement: crate::model::Improvement,
    round: u8,
    market: &mut Vec<crate::model::Improvement>,
) {
    let set = counter_set();
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let previous = c.players[0].clone();
    let mut card_uses_game = BTreeMap::new();
    dispatch_after_clay_construction_with_accumulations(
        &set,
        0,
        &previous,
        Some(improvement),
        &mut c.cards,
        &mut c.players,
        &mut c.public.card_accumulations,
        market,
        &mut delayed_well,
        round,
        &std::collections::BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &mut card_uses_game,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
}

fn b021_receipt(c: &mut CounterCtx, seat: usize, grain: u32) {
    c.players[seat].supply.gain(Good::Grain, grain);
    if crate::card_events::react_to_stock_receipt(
        &mut c.players[seat],
        &mut c.public.card_accumulations,
        &mut c.uses_game,
        crate::trigger_phase::PhaseEvent::AfterGoodGain {
            good: Good::Grain,
            amount: grain,
            source: crate::trigger_phase::GainSource::CardEffect,
        },
    )
    .unwrap()
        && c.players[seat].family < 5
    {
        c.players[seat].family += 1;
        c.players[seat].newborns += 1;
    }
}

/// B021 干し草小屋: the empty-food trigger grows the family exactly once, even
/// though the owner has no free room (the printed no-room family growth).
#[test]
fn b021_empty_food_trigger_grows_family_once_without_a_room() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "4 food start on the card"
    );
    let family_before = c.players[0].family;

    // Four grain receipts drain the card's four food (1 each).
    for _ in 0..4 {
        b021_receipt(&mut c, 0, 1);
    }
    assert_eq!(counter_of(&c, "B021", Good::Food), 0);
    assert_eq!(
        c.players[0].family,
        family_before + 1,
        "the 0-reach must have granted the no-room family growth"
    );

    // A fifth use must not fire the one-time trigger again.
    b021_receipt(&mut c, 0, 1);
    assert_eq!(
        c.players[0].family,
        family_before + 1,
        "the empty trigger fires once per game"
    );
}

/// B021 干し草小屋 at the family cap: the empty-food trigger resolves as a
/// no-op instead of failing the whole carrier action. The base rule caps the
/// family at 5, so the printed growth action is simply unusable there; a
/// hard error used to abort the entire Grain Utilization action (seen as the
/// M7 seeded-benchmark failure "card B021: family is already at the maximum
/// of 5").
#[test]
fn b021_empty_food_trigger_at_family_cap_is_a_no_op() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].family = 5;
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "4 food start on the card"
    );
    let family_before = c.players[0].family;

    // Four grain receipts drain the card's four food; the 0-reach fires
    // the trigger, which can grant nothing at the cap.
    for _ in 0..4 {
        b021_receipt(&mut c, 0, 1);
    }
    assert_eq!(counter_of(&c, "B021", Good::Food), 0);
    assert_eq!(
        c.players[0].family, family_before,
        "the growth is unusable at the cap: no member is added"
    );
    assert_eq!(c.players[0].newborns, 0, "no newborn is granted at the cap");

    // Later actions still succeed and the trigger never re-fires.
    b021_receipt(&mut c, 0, 1);
    assert_eq!(c.players[0].family, family_before);
}

/// The empty-trigger one-shot latch must stay OUT of `card_accumulations`:
/// the state validator rejects any accumulation key that is not a played card
/// id, so the former synthetic `B021_empty_fired` entry made every state after
/// the trigger illegal ("card_accumulations: … accumulation on unplayed card",
/// PR #1945 M7 benchmark). The latch lives in `card_uses_game` under the B134
/// composite-key pattern instead, and the resource map only ever carries real
/// played-card keys.
#[test]
fn b021_empty_trigger_latch_lives_outside_the_resource_map() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    for _ in 0..4 {
        b021_receipt(&mut c, 0, 1);
    }
    assert_eq!(counter_of(&c, "B021", Good::Food), 0);

    // The fired latch must never enter the resource map as a synthetic key.
    if let Some(cards) = c.public.card_accumulations.get(&0) {
        assert!(
            !cards.keys().any(|key| key.ends_with("_empty_fired")),
            "card_accumulations must not carry a synthetic fired key"
        );
    }
    // Validator parity: every accumulation key of the owner is a played card.
    let cards = c
        .public
        .card_accumulations
        .get(&0)
        .map(|cards| cards.keys().cloned().collect::<Vec<_>>())
        .unwrap_or_default();
    for key in cards {
        assert!(
            c.players[0].played_cards.contains(&key),
            "card_accumulations must not carry the unplayed key {key}"
        );
    }

    // The latch itself is recorded in the per-game use ledger.
    assert!(
        c.uses_game
            .keys()
            .any(|key| key.starts_with("B021:empty_trigger:")),
        "the fired latch must live in card_uses_game"
    );

    // And the persisted latch still prevents a second firing.
    let family_after_drain = c.players[0].family;
    b021_receipt(&mut c, 0, 1);
    assert_eq!(
        c.players[0].family, family_after_drain,
        "the latch persists across worker actions"
    );
}

/// B021 発動条件を満たす場合: one receipt of at least one grain takes exactly one food off
/// the card and pays it to the card owner.
#[test]
fn b021_grain_receipt_takes_one_card_food_to_the_owner() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "the on-play placement starts the card at the printed 4 food"
    );
    let owner_food_before = c.players[0].supply.food;
    let family_before = c.players[0].family;

    b021_receipt(&mut c, 0, 3);

    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        3,
        "one food leaves the card per qualifying use"
    );
    assert_eq!(
        c.players[0].supply.food,
        owner_food_before + 1,
        "the taken food is granted to the owner"
    );
    assert_eq!(
        c.players[0].family, family_before,
        "family growth waits until the card is empty"
    );
}

/// B021 発動条件を満たさない場合: a wood accumulation space use must not
/// touch the card. Forest is the space the spec JSON's `after_wood_gain`
/// reading would watch. The space is not a grain receipt.
#[test]
fn b021_non_trigger_space_leaves_card_and_owner_supply_untouched() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    let owner_food_before = c.players[0].supply.food;
    let family_before = c.players[0].family;

    worker_action(&mut c, Space::Forest, None, 5);

    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "a non-trigger space drains nothing"
    );
    assert_eq!(
        c.players[0].supply.food, owner_food_before,
        "no food is granted on a non-trigger space"
    );
    assert_eq!(
        c.players[0].family, family_before,
        "no family growth while food remains"
    );
}

/// B021 対象範囲の境界とタイミング: the take is capped by the remaining card
/// food, and the no-room family growth fires only on the take that crosses
/// 1 -> 0 — after that take pays out, within the same worker action — and
/// never again (once-per-game latch).
#[test]
fn b021_last_food_take_empties_the_card_then_grants_family_growth() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    let owner_food_before = c.players[0].supply.food;
    let family_before = c.players[0].family;

    // Three takes stop at one food left: paid out, but no growth yet.
    for taken in 1u32..=3 {
        b021_receipt(&mut c, 0, 1);
        assert_eq!(
            counter_of(&c, "B021", Good::Food),
            4 - taken,
            "take {taken} drains exactly one food"
        );
        assert_eq!(
            c.players[0].family, family_before,
            "growth must wait while food remains"
        );
    }
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        1,
        "boundary: exactly one food left on the card"
    );
    assert_eq!(
        c.players[0].supply.food,
        owner_food_before + 3,
        "three takes paid out three food"
    );

    // The fourth take crosses 1 -> 0: the owner is paid first, then the empty
    // trigger grants the printed no-room family growth in the same action.
    b021_receipt(&mut c, 0, 1);
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        0,
        "boundary: the last food empties the card"
    );
    assert_eq!(
        c.players[0].supply.food,
        owner_food_before + 4,
        "the final food is still paid to the owner"
    );
    assert_eq!(
        c.players[0].family,
        family_before + 1,
        "the emptying take grants the family growth"
    );

    // Empty: nothing left to take, and the latch keeps the growth one-shot.
    b021_receipt(&mut c, 0, 1);
    assert_eq!(
        c.players[0].supply.food,
        owner_food_before + 4,
        "an empty card pays no further food"
    );
    assert_eq!(
        c.players[0].family,
        family_before + 1,
        "the once-per-game latch prevents a second growth"
    );
}

/// B021 対象範囲の境界（所有者限定）: another seat receiving grain must
/// not drain the owner's card — the dispatch resolves only the actor's own
/// played cards for the actual receipt.
#[test]
fn b021_other_players_grain_receipt_does_not_touch_the_card() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    let owner_food_before = c.players[0].supply.food;
    let other_food_before = c.players[1].supply.food;

    b021_receipt(&mut c, 1, 2);

    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "other players never drain the owner's card"
    );
    assert_eq!(
        c.players[0].supply.food, owner_food_before,
        "the owner is paid nothing for another seat's use"
    );
    assert_eq!(
        c.players[1].supply.food, other_food_before,
        "the other seat gains no card food either"
    );
}

/// B021 タイミングの前後: a grain receipt while B021 is still in
/// hand must not retroactively take anything; playing the card afterwards
/// starts the counter at the printed 4 food, and only then does a use pay.
#[test]
fn b021_grain_receipt_before_play_does_not_retroactively_trigger() {
    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.grain = 4;
    let owner_food_before = c.players[0].supply.food;

    b021_receipt(&mut c, 0, 1);
    assert_eq!(
        c.players[0].supply.food, owner_food_before,
        "no card in play means nothing to take"
    );
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        0,
        "an unplayed card carries no counter"
    );

    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "the on-play placement happens at play time, not before"
    );
    assert_eq!(
        c.players[0].supply.food, owner_food_before,
        "on-play moves food onto the card, not into the supply"
    );

    b021_receipt(&mut c, 0, 1);
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        3,
        "the first post-play use takes one food"
    );
    assert_eq!(
        c.players[0].supply.food,
        owner_food_before + 1,
        "only post-play uses pay the owner"
    );
}

/// B021 コストの支払い（定義レベル）: the printed cost is exactly wood 3 —
/// wood 2 never pays even with reed to spare, and reed never appears in the
/// payment map (spec `play.cost` wood 3 / ledger `cost` wood:3).
#[test]
fn b021_printed_cost_is_exactly_three_wood() {
    let b021 = verified_band_b_counter_cards()
        .into_iter()
        .find(|card| card.id == "B021")
        .expect("B021 must be defined in the band-b counter pool");
    assert_eq!(
        b021.cost,
        vec![(Good::Wood, 3)],
        "printed cost is wood 3 with no reed"
    );

    let mut c = counter_ctx(&["FILLER_OCC"]);
    c.players[0].supply.wood = 2;
    c.players[0].supply.reed = 9;
    assert!(
        !crate::cards::affordable(&b021, &c.players[0], 0),
        "wood 2 plus any number of reed must not pay wood 3"
    );

    c.players[0].supply.wood = 3;
    assert!(
        crate::cards::affordable(&b021, &c.players[0], 0),
        "wood 3 pays the printed cost"
    );
    let costs = crate::cards::card_costs(&b021, &c.players[0], 0, None).expect("cost map");
    assert_eq!(costs.get(&Good::Wood), Some(&3), "exactly wood 3 is due");
    assert!(
        !costs.contains_key(&Good::Reed),
        "reed must not appear in the payment"
    );
}

/// Build the two-seat set the real-game cost test plays from: the verified
/// basic A/B pool plus B021 from the band-b counter pool (the basic pool
/// itself does not carry the counter cards).
fn b021_game_set() -> CardSet {
    let mut set = crate::cards::verified_basic_card_set(2).expect("verified basic card set");
    let b021 = verified_band_b_counter_cards()
        .into_iter()
        .find(|card| card.id == "B021")
        .expect("B021 must be defined in the band-b counter pool");
    set.definitions.push(b021);
    if set.definition("A111").is_none() {
        let card = crate::cards::card_set_for_game(2, true)
            .definition("A111")
            .expect("inert until a room build")
            .clone();
        set.definitions.push(card);
    }
    set.validate(2).expect("extended set must validate");
    set
}

/// Force B021 into seat 0's hand: `CardState::from_hands` requires exactly
/// seven occupations and seven minor improvements per seat, drawn without
/// duplicates from the set.
fn b021_forced_hands(set: &CardSet) -> Vec<Vec<String>> {
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::Occupation)
        .map(|card| card.id.clone())
        .collect();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|card| card.kind == CardKind::MinorImprovement)
        .map(|card| card.id.clone())
        .collect();
    occs.sort();
    minors.sort();
    let b021_pos = minors
        .iter()
        .position(|id| id == "B021")
        .expect("B021 must be part of the set");
    minors.remove(b021_pos);
    let mut seat0_minors = vec!["B021".to_string()];
    seat0_minors.extend(minors.drain(0..6));
    let seat1_minors = minors.drain(0..7).collect::<Vec<_>>();
    let index = occs
        .iter()
        .position(|id| id == "A111")
        .expect("legal occupation");
    let mut seat0_occs = vec![occs.remove(index)];
    seat0_occs.extend(occs.drain(0..6));
    let seat1_occs = occs.drain(0..7).collect::<Vec<_>>();
    vec![
        [seat0_occs, seat0_minors].concat(),
        [seat1_occs, seat1_minors].concat(),
    ]
}

/// B021 コストの支払い（実ゲーム）: a real MeetingPlace minor-improvement
/// play rejects wood 2 (even with reed to spare) before anything moves, and
/// pays exactly three wood once held — reed untouched, the card in play, and
/// the printed 4 food placed on it.
#[test]
fn b021_real_game_play_requires_an_occupation_and_pays_exactly_three_wood() {
    use crate::engine::{Action, Detail};
    let set = b021_game_set();
    let hands = b021_forced_hands(&set);
    let mut game = crate::model::Game::with_cards_and_hands(
        crate::model::Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("the two-seat B021 game must set up");
    assert!(
        game.cards.hands[0].iter().any(|id| id == "B021"),
        "B021 starts in seat 0's hand"
    );
    let play_b021 = || crate::engine::Action {
        space: Space::MeetingPlace,
        detail: crate::engine::Detail::PlayMinor {
            card_id: "B021".to_string(),
        },
    };

    game.public.players[0].supply.wood = 3;
    game.public.active_player = 0;
    let before = game.save_json().unwrap();
    assert!(
        game.apply(play_b021()).is_err(),
        "wood alone does not satisfy the printed occupation prerequisite"
    );
    assert_eq!(
        game.save_json().unwrap(),
        before,
        "invalid play must be atomic"
    );
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A111".into(),
        },
    })
    .unwrap();
    game.apply(Action {
        space: Space::DayLaborer,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.active_player, 0);
    assert!(game.public.players[0]
        .played_cards
        .iter()
        .any(|id| id == "A111"));

    // Wood 2 plus a stock of reed cannot pay the printed wood-3 cost.
    game.public.players[0].supply.wood = 2;
    game.public.players[0].supply.reed = 7;
    game.public.active_player = 0;
    assert!(
        game.apply(play_b021()).is_err(),
        "wood 2 + reed must be rejected before the wood-3 cost is paid"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 2,
        "a rejected play pays nothing"
    );
    assert_eq!(
        game.public.players[0].supply.reed, 7,
        "reed is never part of B021's cost"
    );
    assert!(
        game.cards.hands[0].iter().any(|id| id == "B021"),
        "the card stays in hand after the rejection"
    );
    assert!(
        !game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "B021"),
        "nothing is played after the rejection"
    );

    // Exactly wood 3 pays: wood 3 -> 0, reed untouched, card in play, and
    // the on-play placement puts the printed 4 food on the card.
    game.public.players[0].supply.wood = 3;
    game.public.active_player = 0;
    game.apply(play_b021())
        .expect("wood 3 pays the printed cost at the Meeting Place");
    assert_eq!(
        game.public.players[0].supply.wood, 0,
        "all three wood are paid"
    );
    assert_eq!(
        game.public.players[0].supply.reed, 7,
        "reed stays untouched by the payment"
    );
    assert!(
        !game.cards.hands[0].iter().any(|id| id == "B021"),
        "the card leaves the hand"
    );
    assert!(
        game.public.players[0]
            .played_cards
            .iter()
            .any(|id| id == "B021"),
        "the card lands in the played area"
    );
    let food_on_card = game
        .public
        .card_accumulations
        .get(&0)
        .and_then(|cards| cards.get("B021"))
        .and_then(|goods| goods.get(&Good::Food))
        .copied()
        .unwrap_or(0);
    assert_eq!(
        food_on_card, 4,
        "the on-play placement starts the card at 4 food"
    );
}

/// C148 泥だらけの入居者: the four clay on the card are forced-exchanged for
/// one boar kept on the card (the clay counter drops to zero).
#[test]
fn c148_four_clay_exchange_for_one_boar_on_the_card() {
    let mut c = counter_ctx(&["C148"]);
    seed_counter(&mut c, "C148", Good::Clay, 3);
    worker_action(&mut c, Space::ClayPit, None, 4);
    assert_eq!(
        counter_of(&c, "C148", Good::Clay),
        0,
        "the four clay leave the card"
    );
    assert_eq!(
        counter_of(&c, "C148_boar_on_card", Good::Clay),
        1,
        "one boar now stands on the card"
    );

    // Three more placements refill the clay without firing the trigger again
    // (the trigger needs a full set of four).
    worker_action(&mut c, Space::ClayPit, None, 4);
    worker_action(&mut c, Space::ClayPit, None, 4);
    worker_action(&mut c, Space::ClayPit, None, 4);
    assert_eq!(counter_of(&c, "C148", Good::Clay), 3);
    assert_eq!(counter_of(&c, "C148_boar_on_card", Good::Clay), 1);
}

/// D158 マメな会計士: rounds 1-8 place one food per action use, and three of
/// them move the whole pot to the supply; round 9 stops the placement.
#[test]
fn d158_rounds_one_to_eight_place_food_and_three_move_to_supply() {
    let mut c = counter_ctx(&["D158"]);
    worker_action(&mut c, Space::Forest, None, 5);
    worker_action(&mut c, Space::ClayPit, None, 5);
    assert_eq!(counter_of(&c, "D158", Good::Food), 2, "two placements");
    worker_action(&mut c, Space::ReedBank, None, 5);
    assert_eq!(
        counter_of(&c, "D158", Good::Food),
        0,
        "the 3-threshold drained it"
    );
    assert_eq!(c.players[0].supply.food, 3, "all three moved to the supply");

    // Round 9 is past the printed window: no placement at all.
    worker_action(&mut c, Space::Forest, None, 9);
    assert_eq!(
        counter_of(&c, "D158", Good::Food),
        0,
        "round 9 places nothing"
    );
    assert_eq!(c.players[0].supply.food, 3);
}

/// C115 種まき人: one reed lands on the card per major improvement built.
#[test]
fn c115_major_improvement_build_places_one_reed_on_the_card() {
    let mut c = counter_ctx(&["C115"]);
    let mut market = vec![crate::model::Improvement::Fireplace2];
    improvement_purchase(
        &mut c,
        crate::model::Improvement::Fireplace2,
        6,
        &mut market,
    );
    assert_eq!(
        counter_of(&c, "C115", Good::Reed),
        1,
        "one reed on the card"
    );
}

/// C075 薪: before a cooking improvement is built, up to 4 wood move from the
/// card to the supply; a non-cooking purchase does not touch the card.
#[test]
fn c075_moves_wood_before_building_a_cooking_improvement() {
    let mut c = counter_ctx(&["C075"]);
    seed_counter(&mut c, "C075", Good::Wood, 4);
    let mut market = vec![crate::model::Improvement::ClayOven];
    improvement_purchase(&mut c, crate::model::Improvement::ClayOven, 6, &mut market);
    assert_eq!(
        counter_of(&c, "C075", Good::Wood),
        0,
        "the card's wood moved out"
    );
    assert_eq!(c.players[0].supply.wood, 4, "the supply received it");

    let mut c2 = counter_ctx(&["C075"]);
    seed_counter(&mut c2, "C075", Good::Wood, 4);
    let mut market2 = vec![crate::model::Improvement::Well];
    improvement_purchase(&mut c2, crate::model::Improvement::Well, 6, &mut market2);
    assert_eq!(
        counter_of(&c2, "C075", Good::Wood),
        4,
        "a Well is not cooking"
    );
}

/// E027 貯金箱: six food on the card build one (cheapest) major improvement
/// from the market for free, consuming exactly those six food.
#[test]
fn e027_six_food_build_one_major_improvement_for_free() {
    let mut c = counter_ctx(&["E027"]);
    seed_counter(&mut c, "E027", Good::Food, 6);
    let mut market = vec![
        crate::model::Improvement::Well,
        crate::model::Improvement::Fireplace2,
    ];
    improvement_purchase(
        &mut c,
        crate::model::Improvement::Fireplace2,
        6,
        &mut market,
    );
    assert_eq!(counter_of(&c, "E027", Good::Food), 0, "six food discarded");
    assert!(
        c.players[0]
            .improvements
            .contains(&crate::model::Improvement::Fireplace2),
        "the cheapest market entry (Fireplace2) was built"
    );
    assert!(
        !market.contains(&crate::model::Improvement::Fireplace2),
        "the built improvement left the market"
    );
    assert!(
        market.contains(&crate::model::Improvement::Well),
        "the other stays"
    );
}

/// E027 keeps its food when it cannot pay the six-food price.
#[test]
fn e027_keeps_food_below_six() {
    let mut c = counter_ctx(&["E027"]);
    seed_counter(&mut c, "E027", Good::Food, 5);
    let mut market = vec![crate::model::Improvement::Fireplace2];
    improvement_purchase(
        &mut c,
        crate::model::Improvement::Fireplace2,
        6,
        &mut market,
    );
    assert_eq!(counter_of(&c, "E027", Good::Food), 5, "nothing paid");
    assert!(c.players[0].improvements.is_empty(), "nothing built");
}

/// D118 唐変木: its own play places six wood and grants one back; every later
/// card play grants one more.
#[test]
fn d118_grants_wood_on_every_card_play_including_its_own() {
    let mut c = counter_ctx(&[]);
    play_card(&mut c, "D118");
    assert_eq!(
        counter_of(&c, "D118", Good::Wood),
        5,
        "6 placed minus 1 granted"
    );
    assert_eq!(c.players[0].supply.wood, 1, "the play granted one wood");

    play_card(&mut c, "FILLER_OCC");
    assert_eq!(
        counter_of(&c, "D118", Good::Wood),
        4,
        "one more wood off the card"
    );
    assert_eq!(c.players[0].supply.wood, 2);

    play_card(&mut c, "FILLER_MINOR");
    assert_eq!(counter_of(&c, "D118", Good::Wood), 3);
    assert_eq!(c.players[0].supply.wood, 3);
}

/// E052 小部屋: each room built places that many food on the card, and the
/// feeding phase moves the whole pot to the supply.
#[test]
fn e052_places_food_per_room_and_feeding_moves_it_all() {
    let mut c = counter_ctx(&["E052"]);
    let detail = crate::engine::Detail::Build {
        rooms: vec![1, 2],
        stables: vec![],
    };
    worker_action(&mut c, Space::FarmExpansion, Some(detail), 5);
    assert_eq!(
        counter_of(&c, "E052", Good::Food),
        2,
        "one food per room built"
    );

    // The feeding phase is the harvest dispatch.
    let set = counter_set();
    let mut market: Vec<crate::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    dispatch_harvest_field_with_accumulations(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut c.public.card_accumulations,
        &mut market,
        &mut delayed_well,
        4,
        &std::collections::BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        counter_of(&c, "E052", Good::Food),
        2,
        "the card keeps its pot"
    );
    assert_eq!(c.players[0].supply.food, 2, "an equal amount was gained");
}

/// E110: the generic field dispatch must leave its wood and food unchanged.
#[test]
fn e110_field_dispatch_does_not_deposit_or_grant_feeding_income() {
    let mut c = counter_ctx(&["E110"]);
    seed_counter(&mut c, "E110", Good::Wood, 3);
    let set = counter_set();
    let mut market: Vec<crate::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    dispatch_harvest_field_with_accumulations(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut c.public.card_accumulations,
        &mut market,
        &mut delayed_well,
        4,
        &std::collections::BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    // Field dispatch cannot deposit owner wood or grant feeding income.
    // The real harvest plan exercises both effects in their printed phases.
    assert_eq!(c.players[0].supply.food, 0, "no income in the field phase");
    assert_eq!(
        counter_of(&c, "E110", Good::Wood),
        3,
        "no automatic deposit"
    );
}

/// E162 is not settled automatically by round-start dispatch: the live
/// round-opening decision handles all food and resource changes.
#[test]
fn e162_dispatch_leaves_ownership_choice_to_round_opening() {
    let mut c = counter_ctx(&["E162"]);
    c.players[0].supply.food = 2;
    let set = counter_set();
    let mut market: Vec<crate::model::Improvement> = vec![];
    let mut delayed_well: BTreeMap<u8, Vec<usize>> = BTreeMap::new();
    let mut pending: Option<PendingDecision> = None;
    let mut acc_c = BTreeMap::new();
    let mut uses_game_c = BTreeMap::new();
    dispatch_start_round_with_accumulations(
        &set,
        &mut c.players,
        &mut c.public.card_accumulations,
        &mut c.cards,
        &mut market,
        &mut delayed_well,
        3,
        0,
        &std::collections::BTreeSet::new(),
        &mut acc_c,
        &mut c.budget,
        &mut c.uses,
        &mut uses_game_c,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 2,
        "food is not forced onto the card"
    );
    assert_eq!(counter_of(&c, "E162", Good::Food), 0);
    assert_eq!(
        (
            c.players[0].supply.wood,
            c.players[0].supply.clay,
            c.players[0].supply.reed,
            c.players[0].supply.stone
        ),
        (0, 0, 0, 0),
        "no resource before the owner chooses"
    );

    // No supply food but existing reserve: no forced discard either.
    let mut c2 = counter_ctx(&["E162"]);
    c2.players[0].supply.food = 0;
    seed_counter(&mut c2, "E162", Good::Food, 1);
    let mut acc_c2 = BTreeMap::new();
    let mut uses_game_c2 = BTreeMap::new();
    dispatch_start_round_with_accumulations(
        &set,
        &mut c2.players,
        &mut c2.public.card_accumulations,
        &mut c2.cards,
        &mut market,
        &mut delayed_well,
        3,
        0,
        &std::collections::BTreeSet::new(),
        &mut acc_c2,
        &mut c2.budget,
        &mut c2.uses,
        &mut uses_game_c2,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        counter_of(&c2, "E162", Good::Food),
        1,
        "the card's food is retained until a choice"
    );
    assert_eq!(c2.players[0].supply.wood, 0, "no forced receipt");

    // Neither side has food: neither branch fires and nothing is gained.
    let mut c3 = counter_ctx(&["E162"]);
    c3.players[0].supply.food = 0;
    let mut acc_c3 = BTreeMap::new();
    let mut uses_game_c3 = BTreeMap::new();
    dispatch_start_round_with_accumulations(
        &set,
        &mut c3.players,
        &mut c3.public.card_accumulations,
        &mut c3.cards,
        &mut market,
        &mut delayed_well,
        3,
        0,
        &std::collections::BTreeSet::new(),
        &mut acc_c3,
        &mut c3.budget,
        &mut c3.uses,
        &mut uses_game_c3,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        (
            c3.players[0].supply.wood,
            c3.players[0].supply.clay,
            c3.players[0].supply.reed,
            c3.players[0].supply.stone
        ),
        (0, 0, 0, 0),
        "no action taken, no resource gained"
    );
}

/// E031 室内装飾品: each improvement played AFTER it places one reed on the
/// card (its own play does not count).
#[test]
fn e031_places_reed_on_each_later_minor_improvement_play() {
    let mut c = counter_ctx(&[]);
    play_card(&mut c, "E031");
    assert_eq!(
        counter_of(&c, "E031", Good::Reed),
        0,
        "its own play does not count"
    );
    play_card(&mut c, "FILLER_MINOR");
    assert_eq!(
        counter_of(&c, "E031", Good::Reed),
        1,
        "one reed per later minor"
    );
    assert_eq!(c.players[0].bonus_points, 1);
    play_card(&mut c, "FILLER_MINOR");
    play_card(&mut c, "FILLER_MINOR");
    assert_eq!(
        counter_of(&c, "E031", Good::Reed),
        2,
        "the reed reserve is capped by room count"
    );
    assert_eq!(c.players[0].bonus_points, 2);
    play_card(&mut c, "FILLER_OCC");
    assert_eq!(
        counter_of(&c, "E031", Good::Reed),
        2,
        "an occupation is not an improvement"
    );
}

/// A stable-only Farm Expansion build places nothing for E052 小部屋.
#[test]
fn e052_ignores_stable_only_builds() {
    let mut c = counter_ctx(&["E052"]);
    let detail = crate::engine::Detail::Build {
        rooms: vec![],
        stables: vec![1],
    };
    worker_action(&mut c, Space::FarmExpansion, Some(detail), 5);
    assert_eq!(counter_of(&c, "E052", Good::Food), 0, "no rooms, no food");
}

/// The counter ledger (including C148's synthetic boar slot) is public
/// state: it must survive a save/load round trip exactly, the same
/// shape the full-game save tests exercise.
#[test]
fn counter_ledger_survives_save_and_load_round_trip() {
    let mut c = counter_ctx(&["C148", "D158", "B021"]);
    seed_counter(&mut c, "C148", Good::Clay, 2);
    worker_action(&mut c, Space::ClayPit, None, 4);
    worker_action(&mut c, Space::Forest, None, 5);
    let before = c.public.card_accumulations.clone();
    assert!(
        before
            .get(&0)
            .is_some_and(|cards| cards.contains_key("C148_boar_on_card")),
        "the boar slot must exist before the round trip"
    );

    let json = serde_json::to_string(&before).expect("ledger serialization");
    let after: BTreeMap<usize, BTreeMap<String, BTreeMap<Good, u32>>> =
        serde_json::from_str(&json).expect("ledger round trip");
    assert_eq!(before, after, "the counter ledger must round trip exactly");
}

#[test]
fn b021_real_wheat_stock_receipt_not_sow_and_family_on_r4_harvest() {
    use crate::engine::{Action, Plant};
    use crate::model::{Config, Crop, Game, RoundCard};
    let set = b021_game_set();
    let hands = b021_forced_hands(&set);
    let (config, mut game) = (1..=64)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            };
            let game = Game::with_cards_and_hands_with_start_player(
                config.clone(),
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            (game.public.revealed.contains(&RoundCard::GrainUtilization)
                || game
                    .hidden_round_deck
                    .iter()
                    .rev()
                    .take(2)
                    .any(|card| *card == RoundCard::GrainUtilization))
            .then_some((config, game))
        })
        .expect("Grain Utilization by R3");
    let play = |game: &mut Game, space, detail| {
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let food_left = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B021"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or_default()
    };
    play(&mut game, Space::Forest, Detail::None);
    play(&mut game, Space::GrainSeeds, Detail::None);
    play(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A111".into(),
        },
    );
    play(&mut game, Space::Fishing, Detail::None);
    play(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B021".into(),
        },
    );
    play(&mut game, Space::Fishing, Detail::None);
    assert_eq!(food_left(&game), 4);
    play(&mut game, Space::GrainSeeds, Detail::None);
    assert_eq!(food_left(&game), 3);
    play(&mut game, Space::Forest, Detail::None);
    play(&mut game, Space::Farmland, Detail::Plow { cell: 1 });
    play(&mut game, Space::Fishing, Detail::None);
    play(&mut game, Space::GrainSeeds, Detail::None);
    play(&mut game, Space::Forest, Detail::None);
    assert_eq!(food_left(&game), 2);
    play(
        &mut game,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    );
    assert_eq!(
        food_left(&game),
        2,
        "sowing spends rather than obtains grain"
    );
    play(&mut game, Space::Fishing, Detail::None);
    play(&mut game, Space::GrainSeeds, Detail::None);
    assert_eq!(food_left(&game), 1);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 1);
    assert_eq!(game.public.players[0].family, 2);
    let before_last = game.save_json().unwrap();
    game = Game::load_json(&before_last).unwrap();
    play(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.round, 5);
    assert_eq!(food_left(&game), 0);
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(game.public.players[0].begging, 0);
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    assert_eq!(restored.public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn b021_round_start_sack_cart_growth_notifies_godmother_once() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let mut set = card_set_for_game(2, true);
    if set.definition("B021").is_none() {
        let b021 = verified_band_b_counter_cards()
            .into_iter()
            .find(|card| card.id == "B021")
            .unwrap();
        set.definitions.push(b021);
    }
    let featured = ["B021", "B066", "D126", "E113"];
    assert!(featured.iter().all(|card| set.definition(card).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = if seat != 0 { 0 } else { 2 };
            hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 21,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
    let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
    let counter = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B021"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or_default()
    };
    for round in 1..=7 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Forest,
                Detail::None,
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Lessons,
                occupation("D126"),
                Space::MeetingPlace,
                minor("B021"),
            ),
            3 => (
                Space::Lessons,
                occupation("E113"),
                Space::GrainSeeds,
                Detail::None,
            ),
            4 => (Space::Forest, Detail::None, Space::GrainSeeds, Detail::None),
            5 => (
                Space::MeetingPlace,
                minor("B066"),
                Space::GrainSeeds,
                Detail::None,
            ),
            _ => (Space::Forest, Detail::None, Space::ReedBank, Detail::None),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        if round == 5 || round == 7 {
            assert!(game.public.players[0].round_space_deliveries[&8]
                .iter()
                .any(|entry| entry.card_id == "B066"));
            assert_eq!(counter(&game), 1);
            assert_eq!(game.public.players[0].family, 2);
            assert_eq!(game.public.players[0].supply.vegetable, 0);
            let saved = game.save_json().unwrap();
            game = Game::load_json(&saved).unwrap();
        }
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.round, 8);
    assert_eq!(counter(&game), 0);
    assert_eq!(game.public.players[0].family, 3);
    assert_eq!(
        game.public.players[0].supply.vegetable, 1,
        "E113 must settle once"
    );
    assert_eq!(game.public.players[1].supply.vegetable, 0);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn b021_reservation_and_other_players_reed_use_are_separate_stock_receipts() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Space};

    let mut set = card_set_for_game(3, true);
    if set.definition("B021").is_none() {
        let b021 = verified_band_b_counter_cards()
            .into_iter()
            .find(|card| card.id == "B021")
            .unwrap();
        set.definitions.push(b021);
    }
    let featured = ["B021", "B066", "D126", "A142"];
    for card in featured {
        assert!(set.definition(card).is_some(), "missing {card} in fixture");
    }
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = if seat == 0 { 2 } else { 0 };
            hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 3,
        seed: 21,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
    let minor = |id: &str| Detail::PlayMinor { card_id: id.into() };
    let counter = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B021"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or_default()
    };
    for round in 1..=4 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Forest,
                Detail::None,
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Lessons,
                occupation("D126"),
                Space::MeetingPlace,
                minor("B021"),
            ),
            3 => (
                Space::Forest,
                Detail::None,
                Space::Lessons,
                occupation("A142"),
            ),
            _ => (
                Space::MeetingPlace,
                minor("B066"),
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 2, Space::Grove, Detail::None);
        work(&mut game, 0, second, second_detail);
        if round == 4 {
            assert_eq!(counter(&game), 3);
            let saved = game.save_json().unwrap();
            game = Game::load_json(&saved).unwrap();
        }
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 2, Space::Hollow, Detail::None);
    }
    assert_eq!(game.public.round, 5);
    assert_eq!(counter(&game), 2, "B066 reserved grain has just arrived");
    let supplies = game.public.players[0].supply.clone();
    assert!(supplies.grain > 0 && supplies.food < 2);
    work(
        &mut game,
        0,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    );
    assert_eq!(counter(&game), 2, "spending the seed is not a receipt");
    assert!(game.public.accumulations[&Space::ReedBank] >= 2);
    work(&mut game, 1, Space::ReedBank, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    assert_eq!(
        counter(&game),
        1,
        "A142 receives grain on another player's work"
    );
    assert_eq!(game.public.players[0].supply.grain, supplies.grain);
    assert_eq!(game.public.players[0].supply.food, supplies.food + 1);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 2, Space::Hollow, Detail::None);
    for round in 6..=7 {
        work(&mut game, 0, Space::Forest, Detail::None);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 2, Space::Grove, Detail::None);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        let wood = game.public.players[0].supply.wood;
        let grain = game.public.players[0].supply.grain;
        work(&mut game, 1, Space::DayLaborer, Detail::None);
        work(&mut game, 2, Space::Hollow, Detail::None);
        if round == 7 {
            assert_eq!(
                game.public.players[0].supply.wood,
                wood + 1,
                "the real D126 top token is wood"
            );
            assert!(game.public.players[0].supply.grain <= grain + 1);
        }
    }
    assert_eq!(game.public.round, 8);
    assert_eq!(
        counter(&game),
        0,
        "one remaining food was earned by the real field, not the D126 wood"
    );
    assert_eq!(game.public.players[0].family, 3);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn b021_d066_grain_receipt_is_not_erased_by_the_same_bake() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Improvement, RoundCard, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut set = card_set_for_game(2, true);
    if set.definition("B021").is_none() {
        set.definitions.push(
            verified_band_b_counter_cards()
                .into_iter()
                .find(|card| card.id == "B021")
                .unwrap(),
        );
    }
    let featured = ["B021", "D066", "A111"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                match kind {
                    CardKind::Occupation => 1,
                    CardKind::MinorImprovement => 2,
                    _ => 0,
                }
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let (config, mut game) = (1..=64)
        .find_map(|seed| {
            let config = Config {
                players: 2,
                seed,
                additional_action_space_enabled: false,
            };
            let game = Game::with_cards_and_hands_with_start_player(
                config.clone(),
                set.clone(),
                hands.clone(),
                0,
            )
            .unwrap();
            let mut early = game.public.revealed.clone();
            early.extend(game.hidden_round_deck.iter().rev().take(2).copied());
            early
                .contains(&RoundCard::MajorImprovement)
                .then_some((config, game))
        })
        .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A111".into(),
                },
                Space::Forest,
                Detail::None,
            ),
            2 => (
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B021".into(),
                },
                Space::ClayPit,
                Detail::None,
            ),
            _ => (
                Space::ClayPit,
                Detail::None,
                Space::MajorImprovement,
                Detail::Buy {
                    improvement: Improvement::Fireplace2,
                    instant_bake: 0,
                },
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        work(&mut game, 1, Space::DayLaborer, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "D066".into(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    let before = game.public.players[0].supply.clone();
    assert_eq!(before.grain, 0);
    assert_eq!(before.clay, 1);
    let action = Action {
        space: Space::GrainUtilization,
        detail: Detail::Sow {
            plantings: vec![],
            bake: 1,
        },
    };
    let Transition::Paused(pending) = game.apply_with_decisions(action).unwrap() else {
        panic!("D066 exchange must be decided before the bake");
    };
    assert!(
        matches!(&pending.kind, PendingKind::BeforeWorkerExchange {source_card,..}
        if source_card == "D066")
    );
    let held = game.save_json().unwrap();
    let mut declined = Game::load_json(&held).unwrap();
    assert!(declined
        .resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: false })
        .is_err());
    assert_eq!(declined.save_json().unwrap(), held);
    game = Game::load_json(&held).unwrap();
    game.resolve_pending_and_resume(PendingResolution::BeforeWorkerExchange { take: true })
        .unwrap();
    let after = &game.public.players[0].supply;
    assert_eq!(after.clay, 0);
    assert_eq!(
        after.grain, 0,
        "the newly received grain was baked immediately"
    );
    assert_eq!(after.food, before.food + 3, "B021 food plus fireplace bake");
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);
}

#[test]
fn b021_c072_extra_field_phase_receives_crop_once_and_replays() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Space};
    use crate::pending::{MajorOrMinorOption, PendingKind, PendingResolution, Transition};

    let mut set = card_set_for_game(2, true);
    if set.definition("B021").is_none() {
        set.definitions.push(
            verified_band_b_counter_cards()
                .into_iter()
                .find(|card| card.id == "B021")
                .unwrap(),
        );
    }
    let featured = ["B021", "C072", "D066", "D126", "A111"];
    for id in featured {
        assert!(set.definition(id).is_some(), "{id} must be in the 2p pool");
    }
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    3
                }
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 72,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=3 {
        let (space, detail, other_space, other_detail) = match round {
            1 => (
                Space::Forest,
                Detail::None,
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "D126".into(),
                },
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B021".into(),
                },
            ),
            _ => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A111".into(),
                },
                Space::GrainSeeds,
                Detail::None,
            ),
        };
        work(&mut game, 0, space, detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, other_space, other_detail);
        work(&mut game, 1, Space::DayLaborer, Detail::None);
    }
    work(
        &mut game,
        0,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![Plant {
                cell: 2,
                crop: Crop::Grain,
                extra: false,
            }],
            bake: 0,
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    let before = game.public.players[0].supply.clone();
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
    let Transition::Paused(pending) = game
        .apply_with_decisions(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "C072".into(),
            },
        })
        .unwrap()
    else {
        panic!("the extra field phase precedes a mandatory improvement");
    };
    let PendingKind::MajorOrMinorImprovementAction { options, .. } = &pending.kind else {
        panic!("C072 must offer a legal major or minor improvement");
    };
    let option = options
        .iter()
        .position(
            |entry| matches!(entry, MajorOrMinorOption::Minor {card_id,..} if card_id=="D066"),
        )
        .expect("D066 is a legal free minor");
    let after = &game.public.players[0].supply;
    assert_eq!(after.grain, before.grain + 1);
    assert_eq!(after.wood, before.wood + 1, "D126's next reward is wood");
    assert_eq!(
        after.food, before.food,
        "C072 food cost is offset by B021 once"
    );
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 2);
    let saved = game.save_json().unwrap();
    game = Game::load_json(&saved).unwrap();
    game.resolve_pending_and_resume(PendingResolution::MajorOrMinorImprovementAction {
        option: Some(option),
    })
    .unwrap();
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 2);
    let restored = Game::load_json(&game.save_json().unwrap()).unwrap();
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(restored.public, game.public);
    assert_eq!(replay.public, game.public);
}

#[test]
fn b021_d072_extra_crop_is_separate_from_the_ordinary_field_batch() {
    use crate::breeding::BreedingPlan;
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail, Plant};
    use crate::harvest::{FeedingPlan, SimpleHarvestDetails};
    use crate::model::{Config, Crop, Game, Space};

    let mut set = card_set_for_game(2, true);
    if set.definition("B021").is_none() {
        set.definitions.push(
            verified_band_b_counter_cards()
                .into_iter()
                .find(|card| card.id == "B021")
                .unwrap(),
        );
    }
    assert!(set.definition("D072").is_some());
    let featured = ["B021", "D072", "A111"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let kept = if seat == 0 {
                match kind {
                    CardKind::Occupation => 1,
                    CardKind::MinorImprovement => 2,
                    _ => 0,
                }
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - kept).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 72,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    for round in 1..=4 {
        let (first, first_detail, second, second_detail) = match round {
            1 => (
                Space::Lessons,
                Detail::PlayOccupation {
                    card_id: "A111".into(),
                },
                Space::Farmland,
                Detail::Plow { cell: 2 },
            ),
            2 => (
                Space::Forest,
                Detail::None,
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "B021".into(),
                },
            ),
            3 => (
                Space::FarmExpansion,
                Detail::Build {
                    rooms: vec![],
                    stables: vec![6],
                },
                Space::GrainSeeds,
                Detail::None,
            ),
            _ => (
                Space::GrainUtilization,
                Detail::Sow {
                    plantings: vec![Plant {
                        cell: 2,
                        crop: Crop::Grain,
                        extra: false,
                    }],
                    bake: 0,
                },
                Space::MeetingPlace,
                Detail::PlayMinor {
                    card_id: "D072".into(),
                },
            ),
        };
        work(&mut game, 0, first, first_detail);
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, second, second_detail);
        if round != 4 {
            work(&mut game, 1, Space::DayLaborer, Detail::None);
        }
    }
    let saved = game.save_json().unwrap();
    let counter = |g: &Game| g.public.card_accumulations[&0]["B021"][&Good::Food];
    assert_eq!(counter(&game), 3);
    for extra in [false, true] {
        let mut branch = Game::load_json(&saved).unwrap();
        let action = Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        };
        let feeding = vec![
            FeedingPlan {
                d072_extra_harvest_fields: if extra { vec![2] } else { vec![] },
                ..FeedingPlan::default()
            },
            FeedingPlan::default(),
        ];
        let breeding: Vec<_> = branch
            .public
            .players
            .iter()
            .map(BreedingPlan::simple)
            .collect();
        branch
            .apply_with_plans(action, Some(feeding), Some(breeding), &SimpleHarvestDetails)
            .unwrap();
        assert_eq!(branch.public.round, 5);
        assert_eq!(counter(&branch), if extra { 1 } else { 2 });
        let replay = Game::replay_with_setup_and_start_player(
            config.clone(),
            set.clone(),
            Some(hands.clone()),
            Some(0),
            &branch.log.events,
        )
        .unwrap();
        assert_eq!(replay.public, branch.public);
    }
}

#[test]
fn b021_b003_legacy_live_occupation_credit_is_not_the_projection_path() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let mut set = card_set_for_game(2, true);
    if set.definition("B021").is_none() {
        set.definitions.push(
            verified_band_b_counter_cards()
                .into_iter()
                .find(|card| card.id == "B021")
                .unwrap(),
        );
    }
    let featured = ["B021", "B003", "A111", "A112"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set.definitions.iter().filter(|card| {
            card.kind == kind
                && !featured.contains(&card.id.as_str())
                && (kind != CardKind::Occupation || card.id.as_str() > "A112")
        });
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 { 2 } else { 0 };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 21,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let play = |game: &mut Game, space, detail| {
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    play(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A111".into(),
        },
    );
    play(&mut game, Space::Fishing, Detail::None);
    play(&mut game, Space::Forest, Detail::None);
    play(&mut game, Space::DayLaborer, Detail::None);
    play(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B021".into(),
        },
    );
    play(&mut game, Space::Fishing, Detail::None);
    play(&mut game, Space::DayLaborer, Detail::None);
    play(&mut game, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 3);
    let before = game.public.players[0].supply.clone();
    assert!(before.food >= 2);
    play(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B003".into(),
        },
    );
    let owner = &game.public.players[0];
    assert!(owner.played_cards.iter().any(|id| id == "A112"));
    assert_eq!(owner.supply.grain, before.grain + 1);
    assert_eq!(owner.supply.food, before.food - 1);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
    let state = game.public.clone();
    let loaded = Game::load_json(&game.save_json().unwrap()).unwrap();
    let replay = Game::replay_with_setup_and_start_player(
        config,
        set,
        Some(hands),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(loaded.public, state);
    assert_eq!(replay.public, state);
}

// ---------------- B055 整備保証 (Maintenance Premium) ----------------

#[test]
fn b055_definition_matches_the_printed_card_and_precondition() {
    use crate::cards::{can_play, CardDefinition, CardSet};
    use crate::model::{Player, Space};

    let definition = verified_band_b_counter_cards()
        .into_iter()
        .find(|card| card.id == "B055")
        .expect("B055 must be defined in the band-b counter pool");
    assert_eq!(definition.kind, CardKind::MinorImprovement);
    assert!(definition.cost.is_empty(), "B055 has no play cost");
    assert_eq!(definition.points, 0);
    assert_eq!(definition.post_play, PostPlayDestination::PlayedArea);
    assert!(definition.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: crate::cards::CardRequirement::MinimumOccupations(2)
        }
    )));
    assert!(definition.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::OnPlayPlaceOnCard {
            good: Good::Food,
            amount: 3
        }
    )));
    for space in [Space::Forest, Space::Copse, Space::Grove] {
        assert!(definition.effects.iter().any(|effect| matches!(
            effect,
            CardEffect::AfterWorkerGainFromCard {
                space: s,
                good: Good::Food,
                amount: 1
            } if *s == space
        )));
    }
    assert!(definition.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterRenovationRestockCard {
            good: Good::Food,
            refill_to: 3
        }
    )));

    let mut definitions = vec![definition.clone()];
    for index in 0..2 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("B055_TEST_OCC_{index}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };
    let mut player = Player::new(0, 0);
    assert!(
        !can_play(&set, &definition, &player, 1, 0),
        "B055 needs two occupations already played"
    );
    player.played_cards.push("B055_TEST_OCC_0".into());
    assert!(
        !can_play(&set, &definition, &player, 1, 0),
        "one played occupation is not enough"
    );
    player.played_cards.push("B055_TEST_OCC_1".into());
    assert!(
        can_play(&set, &definition, &player, 1, 0),
        "two occupations satisfy the printed prerequisite"
    );
}

#[test]
fn b055_on_play_places_three_food_on_the_card() {
    // B055 prints a two-occupation prerequisite; satisfy it so the play
    // dispatch reaches the on-play counter effect.
    let mut c = counter_ctx(&["FILLER_OCC", "FILLER_OCC_2"]);
    let food_before = c.players[0].supply.food;
    play_card(&mut c, "B055");
    assert_eq!(
        counter_of(&c, "B055", Good::Food),
        3,
        "on play the card takes 3 food from the general supply"
    );
    assert_eq!(
        c.players[0].supply.food, food_before,
        "the owner's own food is untouched"
    );
}

#[test]
fn b055_wood_spaces_take_one_food_per_use_and_stop_at_zero() {
    let mut c = counter_ctx(&["B055"]);
    seed_counter(&mut c, "B055", Good::Food, 3);

    for (index, space) in [Space::Forest, Space::Copse, Space::Grove]
        .into_iter()
        .enumerate()
    {
        let before = c.players[0].supply.food;
        worker_action(&mut c, space, None, 1);
        assert_eq!(
            counter_of(&c, "B055", Good::Food),
            2 - index as u32,
            "each wood accumulation use takes 1 food off the card"
        );
        assert_eq!(
            c.players[0].supply.food,
            before + 1,
            "the taken food belongs to the owner"
        );
    }

    let before = c.players[0].supply.food;
    worker_action(&mut c, Space::Forest, None, 1);
    assert_eq!(
        counter_of(&c, "B055", Good::Food),
        0,
        "an empty card never goes negative"
    );
    assert_eq!(
        c.players[0].supply.food, before,
        "an empty card yields no food"
    );
}

#[test]
fn b055_non_wood_space_does_not_take_food() {
    let mut c = counter_ctx(&["B055"]);
    seed_counter(&mut c, "B055", Good::Food, 3);
    let before = c.players[0].supply.food;
    worker_action(&mut c, Space::ClayPit, None, 1);
    assert_eq!(
        counter_of(&c, "B055", Good::Food),
        3,
        "clay pit is not a wood accumulation space"
    );
    assert_eq!(c.players[0].supply.food, before);
}

fn b055_renovate(c: &mut CounterCtx) {
    let set = counter_set();
    let previous = c.players[0].clone();
    c.players[0].house = crate::model::House::Clay;
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut pending = None;
    let mut card_uses_game = BTreeMap::new();
    dispatch_after_clay_construction_with_accumulations(
        &set,
        0,
        &previous,
        None,
        &mut c.cards,
        &mut c.players,
        &mut c.public.card_accumulations,
        &mut market,
        &mut delayed_well,
        1,
        &std::collections::BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &mut card_uses_game,
        &c.limits,
        &mut pending,
        false,
    )
    .expect("the renovation dispatch resolves");
    assert!(pending.is_none(), "B055 never asks for a decision");
}

#[test]
fn b055_renovation_restocks_to_three_from_any_stock() {
    for (before, after) in [(0, 3), (1, 3), (3, 3)] {
        let mut c = counter_ctx(&["B055"]);
        seed_counter(&mut c, "B055", Good::Food, before);
        let owner_food = c.players[0].supply.food;
        b055_renovate(&mut c);
        assert_eq!(
            counter_of(&c, "B055", Good::Food),
            after,
            "renovation tops the card up to 3, never more"
        );
        assert_eq!(
            c.players[0].supply.food, owner_food,
            "restocking comes from the general supply, not the owner"
        );
    }
}

#[test]
fn b055_exhausted_then_renovate_refills_the_card() {
    let mut c = counter_ctx(&["B055"]);
    seed_counter(&mut c, "B055", Good::Food, 1);
    worker_action(&mut c, Space::Forest, None, 1);
    assert_eq!(counter_of(&c, "B055", Good::Food), 0);
    assert_eq!(c.players[0].supply.food, 1);
    b055_renovate(&mut c);
    assert_eq!(counter_of(&c, "B055", Good::Food), 3);
}

#[test]
fn b055_organic_food_reserve_matches_logged_replay_before_and_after_draw() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(2, true);
    let featured = ["B055", "A111", "A112"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 55,
        additional_action_space_enabled: false,
    };
    let mut game =
        Game::with_cards_and_hands_with_start_player(config.clone(), set.clone(), hands.clone(), 0)
            .unwrap();
    let play = |game: &mut Game, space, detail| {
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    play(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A111".into(),
        },
    );
    play(&mut game, Space::Fishing, Detail::None);
    play(&mut game, Space::Forest, Detail::None);
    play(&mut game, Space::DayLaborer, Detail::None);
    play(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A112".into(),
        },
    );
    play(&mut game, Space::Fishing, Detail::None);
    play(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B055".into(),
        },
    );
    let count = |g: &Game| {
        g.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("B055"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or(0)
    };
    assert_eq!(count(&game), 3);
    play(&mut game, Space::DayLaborer, Detail::None);
    let before = game.public.players[0].supply.food;
    play(&mut game, Space::Forest, Detail::None);
    assert_eq!(count(&game), 2);
    assert_eq!(game.public.players[0].supply.food, before + 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    let replay = Game::replay_with_setup_and_start_player(
        config.clone(),
        set.clone(),
        Some(hands.clone()),
        Some(0),
        &game.log.events,
    )
    .unwrap();
    assert_eq!(replay.public, game.public);

    for (good, quantity) in [
        (Good::Food, Some(3)),
        (Good::Food, None),
        (Good::Wood, Some(1)),
    ] {
        let mut forged = game.clone();
        let card = forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut("B055")
            .unwrap();
        if let Some(quantity) = quantity {
            card.insert(good, quantity);
        } else {
            card.remove(&good);
        }
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved B055 counters"), "{error}");
    }

    // Complete round 3 with enough clay and round 4 with enough reed.
    // Harvest feeding is ordinary; it may change food but not the card reserve.
    play(&mut game, Space::Fishing, Detail::None);
    assert_eq!(count(&game), 2, "rival Fishing leaves reserve unchanged");
    assert_eq!(
        game.public.active_player, 0,
        "ClayPit belongs to B055 owner"
    );
    play(&mut game, Space::ClayPit, Detail::None);
    assert_eq!(count(&game), 2, "non-renovation ClayPit cannot restock");
    play(&mut game, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.active_player, 0, "R4 starts with B055 owner");
    assert_eq!(count(&game), 2, "R3 round tail preserves reserve");
    play(&mut game, Space::ReedBank, Detail::None);
    play(&mut game, Space::Fishing, Detail::None);
    assert_eq!(
        game.public.active_player, 0,
        "second Forest belongs to B055 owner"
    );
    assert_eq!(count(&game), 2, "non-wood placements preserve reserve");
    let food_before_second_draw = game.public.players[0].supply.food;
    play(&mut game, Space::Forest, Detail::None);
    assert_eq!(
        count(&game),
        1,
        "second genuine Forest spends one reserve food immediately"
    );
    assert_eq!(
        game.public.players[0].supply.food,
        food_before_second_draw + 1,
        "second Forest transfers one food to owner"
    );
    play(&mut game, Space::DayLaborer, Detail::None);
    assert_eq!(count(&game), 1, "R4 harvest preserves reserve");
    for round in 5..=7 {
        assert_eq!(game.public.round, round);
        if game.legal_spaces().contains(&Space::HouseRedevelopment) {
            let previous_food = game.public.players[0].supply.food;
            assert!(count(&game) < 3);
            play(
                &mut game,
                Space::HouseRedevelopment,
                Detail::Renovate {
                    bonus_improvement: None,
                    instant_bake: 0,
                    pastures: vec![],
                },
            );
            assert_eq!(game.public.players[0].house, crate::model::House::Clay);
            assert_eq!(count(&game), 3);
            assert_eq!(game.public.players[0].supply.food, previous_food);
            assert_eq!(
                Game::load_json(&game.save_json().unwrap()).unwrap().public,
                game.public
            );
            let replay = Game::replay_with_setup_and_start_player(
                config,
                set,
                Some(hands),
                Some(0),
                &game.log.events,
            )
            .unwrap();
            assert_eq!(replay.public, game.public);
            return;
        }
        play(&mut game, Space::Forest, Detail::None);
        play(&mut game, Space::Fishing, Detail::None);
        play(&mut game, Space::ClayPit, Detail::None);
        play(&mut game, Space::DayLaborer, Detail::None);
    }
    panic!("House Redevelopment must be revealed by the end of stage 2");
}

#[test]
fn b021_organic_saved_reserve_cannot_forge_the_last_growth_trigger() {
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    let set = b021_game_set();
    let hands = b021_forced_hands(&set);
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 21,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, space, detail| {
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::GrainSeeds, Detail::None);
    work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A111".into(),
        },
    );
    work(&mut game, Space::Fishing, Detail::None);
    work(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B021".into(),
        },
    );
    work(&mut game, Space::Fishing, Detail::None);
    work(&mut game, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.players[0].family, 2);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
    let saved = game.save_json().unwrap();
    assert_eq!(Game::load_json(&saved).unwrap().public, game.public);

    for (good, quantity) in [
        (Good::Food, Some(1)),
        (Good::Food, Some(4)),
        (Good::Food, None),
        (Good::Wood, Some(1)),
    ] {
        let mut forged = game.clone();
        let reserve = forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut("B021")
            .unwrap();
        if let Some(amount) = quantity {
            reserve.insert(good, amount);
        } else {
            reserve.remove(&good);
        }
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved B021 counters"), "{error}");
    }

    // A forged spent latch suppresses the legitimate future family growth
    // even when the card reserve and historical v5 hash remain unchanged.
    let key = "B021:empty_trigger:Food:0".to_owned();
    assert!(!game.public.card_uses_game.contains_key(&key));
    let mut forged = game.clone();
    forged.public.card_uses_game.insert(key, 1);
    assert_eq!(forged.state_hash(), game.state_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved B021 growth latch"), "{error}");

    game = Game::load_json(&saved).unwrap();
    work(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.round, 3);
    work(&mut game, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.players[0].family, 2);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 2);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    work(&mut game, Space::Fishing, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.round, 4);
    work(&mut game, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 1);
    work(&mut game, Space::Fishing, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    assert_eq!(game.public.round, 5);
    work(&mut game, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.players[0].family, 3);
    let key = "B021:empty_trigger:Food:0";
    assert_eq!(game.public.card_uses_game.get(key), Some(&1));
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    let mut forged = game.clone();
    forged.public.card_uses_game.remove(key);
    assert_eq!(forged.state_hash(), game.state_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved B021 growth latch"), "{error}");
}

#[test]
fn d118_organic_saved_wood_reserve_matches_actual_card_plays() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(2, true);
    let featured = ["D118", "A111", "B055"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut pool = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(pool.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 118,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, space, detail| {
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D118".into(),
        },
    );
    let reserve = |game: &Game| game.public.card_accumulations[&0]["D118"][&Good::Wood];
    assert_eq!(reserve(&game), 5);
    assert_eq!(game.public.players[0].supply.wood, 1);
    work(&mut game, Space::Fishing, Detail::None);
    work(&mut game, Space::Forest, Detail::None);
    work(&mut game, Space::DayLaborer, Detail::None);
    assert_eq!(game.public.round, 2);
    assert_eq!(reserve(&game), 5);
    let before = game.public.players[0].supply.wood;
    work(
        &mut game,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "A111".into(),
        },
    );
    assert_eq!(reserve(&game), 4);
    assert_eq!(game.public.players[0].supply.wood, before + 1);
    work(&mut game, Space::Fishing, Detail::None);
    let before_minor = game.public.players[0].supply.wood;
    work(
        &mut game,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B055".into(),
        },
    );
    assert_eq!(reserve(&game), 3);
    assert_eq!(game.public.players[0].supply.wood, before_minor + 1);
    assert_eq!(game.public.card_accumulations[&0]["B055"][&Good::Food], 3);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
    for (good, quantity) in [
        (Good::Wood, Some(5)),
        (Good::Wood, Some(1)),
        (Good::Wood, None),
        (Good::Food, Some(1)),
    ] {
        let mut forged = game.clone();
        let counter = forged
            .public
            .card_accumulations
            .get_mut(&0)
            .unwrap()
            .get_mut("D118")
            .unwrap();
        if let Some(amount) = quantity {
            counter.insert(good, amount);
        } else {
            counter.remove(&good);
        }
        assert_eq!(forged.state_hash(), game.state_hash());
        let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
        assert!(error.contains("saved D118 wood reserve"), "{error}");
    }
}

#[test]
fn c120_real_grain_receipts_not_sow_and_two_crop_harvest() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail, Plant};
    use crate::model::{Config, Crop, Game, Space};

    let set = card_set_for_game(2, true);
    let mut hands = vec![vec!["C120".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C120");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 120,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let reserve = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("C120"))
            .and_then(|goods| goods.get(&Good::Clay))
            .copied()
            .unwrap_or_default()
    };
    work(&mut game, 0, Space::Fishing, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "C120".into(),
        },
    );
    assert_eq!(reserve(&game), 8);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    for cell in [1, 2] {
        let clay_before = game.public.players[0].supply.clay;
        let before = reserve(&game);
        work(&mut game, 0, Space::Farmland, Detail::Plow { cell });
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        assert_eq!(reserve(&game), before - 1);
        assert_eq!(game.public.players[0].supply.clay, clay_before + 1);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.round, 4);
    assert_eq!(reserve(&game), 6);
    let soil_clay = game.public.players[0].supply.clay;
    work(
        &mut game,
        0,
        Space::GrainUtilization,
        Detail::Sow {
            plantings: vec![
                Plant {
                    cell: 1,
                    crop: Crop::Grain,
                    extra: false,
                },
                Plant {
                    cell: 2,
                    crop: Crop::Grain,
                    extra: false,
                },
            ],
            bake: 0,
        },
    );
    assert_eq!(reserve(&game), 6);
    assert_eq!(game.public.players[0].supply.clay, soil_clay);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::GrainSeeds, Detail::None);
    assert_eq!(reserve(&game), 5);
    let saved = game.save_json().unwrap();
    game = Game::load_json(&saved).unwrap();
    let before_harvest = game.public.players[0].supply.clay;
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 5);
    assert_eq!(reserve(&game), 3);
    assert_eq!(game.public.players[0].supply.clay, before_harvest + 2);
    for round in 5..=8 {
        assert_eq!(game.public.round, round);
        let before = reserve(&game);
        let clay_before = game.public.players[0].supply.clay;
        work(&mut game, 0, Space::GrainSeeds, Detail::None);
        assert_eq!(reserve(&game), before.saturating_sub(1));
        assert_eq!(
            game.public.players[0].supply.clay,
            clay_before + before.min(1)
        );
        work(&mut game, 1, Space::Fishing, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(reserve(&game), 0);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn c120_and_b021_share_the_real_rival_triggered_grain_receipt() {
    use crate::cards::{card_set_for_game, CardKind};
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(3, true);
    let featured = ["C120", "A142", "B021"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 3,
            seed: 120,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    work(&mut game, 0, Space::Lessons, occupation("C120"));
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 2, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::Lessons, occupation("A142"));
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 2, Space::Hollow, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B021".into(),
        },
    );
    // A142's existing headless policy takes the free grain only when
    // food is below two. Reach that state through the real R4 feeding,
    // not by editing the supply or changing the card policy.
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 2, Space::Hollow, Detail::None);
    assert_eq!(game.public.round, 4);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 2, Space::Grove, Detail::None);
    work(&mut game, 0, Space::ClayPit, Detail::None);
    work(&mut game, 1, Space::DayLaborer, Detail::None);
    work(&mut game, 2, Space::Hollow, Detail::None);
    assert_eq!(game.public.round, 5);
    work(&mut game, 0, Space::Forest, Detail::None);
    assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 8);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 4);
    assert!(game.public.accumulations[&Space::ReedBank] >= 2);
    let before = game.public.players[0].supply.clone();
    assert!(before.food < 2);
    work(&mut game, 1, Space::ReedBank, Detail::None);
    assert_eq!(game.public.players[0].supply.grain, before.grain + 1);
    assert_eq!(game.public.players[0].supply.clay, before.clay + 1);
    assert_eq!(game.public.players[0].supply.food, before.food + 1);
    assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn c102_real_wood_return_receipt_notifies_c120_and_b021() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let set = card_set_for_game(2, true);
    let featured = ["C120", "C102", "B021"];
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let reserved = if seat == 0 {
                if kind == CardKind::Occupation {
                    2
                } else {
                    1
                }
            } else {
                0
            };
            hand.extend(deck.by_ref().take(7 - reserved).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 102,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .unwrap();
    let work = |game: &mut Game, seat, space, detail| {
        assert_eq!(game.public.active_player, seat);
        assert!(game.legal_spaces().contains(&space));
        game.apply(Action { space, detail }).unwrap();
    };
    let occupation = |id: &str| Detail::PlayOccupation { card_id: id.into() };
    work(&mut game, 0, Space::Lessons, occupation("C120"));
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::GrainSeeds, Detail::None);
    work(&mut game, 0, Space::Lessons, occupation("C102"));
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "B021".into(),
        },
    );
    work(&mut game, 1, Space::GrainSeeds, Detail::None);
    assert_eq!(game.public.round, 3);
    assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 8);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 4);
    let Transition::Paused(offer) = game
        .apply_with_decisions(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .unwrap()
    else {
        panic!("C102 must offer the real wood return");
    };
    assert!(
        matches!(&offer.kind, PendingKind::Custom { source_card, payload }
        if source_card == "C102" && payload["action"] == "space_return_or_place_exchange")
    );
    let before = game.public.players[0].supply.clone();
    let answer = |confirmed| PendingResolution::Custom {
        payload: serde_json::json!({"confirmed": confirmed}),
    };
    let mut decline = game.clone();
    decline.resolve_pending_and_resume(answer(false)).unwrap();
    assert_eq!(
        decline.public.card_accumulations[&0]["C120"][&Good::Clay],
        8
    );
    assert_eq!(
        decline.public.card_accumulations[&0]["B021"][&Good::Food],
        4
    );
    assert_eq!(decline.public.players[0].supply, before);
    assert_eq!(
        Game::load_json(&decline.save_json().unwrap())
            .unwrap()
            .public,
        decline.public
    );
    game.resolve_pending_and_resume(answer(true)).unwrap();
    let supply = &game.public.players[0].supply;
    assert_eq!(supply.wood, before.wood - 4);
    assert_eq!(supply.stone, before.stone + 2);
    assert_eq!(supply.reed, before.reed + 1);
    assert_eq!(supply.clay, before.clay + 2);
    assert_eq!(supply.grain, before.grain + 1);
    assert_eq!(supply.food, before.food + 1);
    assert_eq!(game.public.card_accumulations[&0]["C120"][&Good::Clay], 7);
    assert_eq!(game.public.card_accumulations[&0]["B021"][&Good::Food], 3);
    assert_eq!(game.public.accumulations[&Space::Forest], 4);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn d158_real_saved_food_reserve_must_match_logged_replay() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(4, true);
    assert!(set.definition("D158").is_some());
    let mut hands = vec![vec!["D158".to_owned()], vec![], vec![], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "D158");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 4,
            seed: 158,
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
    let reserve = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("D158"))
            .and_then(|goods| goods.get(&Good::Food))
            .copied()
            .unwrap_or(0)
    };
    work(
        &mut game,
        0,
        Space::Lessons,
        Detail::PlayOccupation {
            card_id: "D158".into(),
        },
    );
    let initial = reserve(&game);
    assert!(initial <= 1);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    work(&mut game, 2, Space::Fishing, Detail::None);
    work(&mut game, 3, Space::Grove, Detail::None);
    assert_eq!(reserve(&game), initial);
    work(&mut game, 0, Space::Forest, Detail::None);
    let stored = reserve(&game);
    assert_eq!(stored, initial + 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    let forged_amount = if stored == 1 { 2 } else { 1 };
    *forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("D158")
        .unwrap()
        .get_mut(&Good::Food)
        .unwrap() = forged_amount;
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved D158 food reserve"), "{error}");

    work(&mut game, 1, Space::GrainSeeds, Detail::None);
    work(&mut game, 2, Space::ReedBank, Detail::None);
    work(&mut game, 3, Space::Hollow, Detail::None);
    assert_eq!(game.public.round, 2);
    let food = game.public.players[0].supply.food;
    work(&mut game, 0, Space::Forest, Detail::None);
    if stored == 1 {
        assert_eq!(reserve(&game), 2);
        work(&mut game, 1, Space::ClayPit, Detail::None);
        work(&mut game, 2, Space::Fishing, Detail::None);
        work(&mut game, 3, Space::Grove, Detail::None);
        work(&mut game, 0, Space::ReedBank, Detail::None);
    }
    assert_eq!(reserve(&game), 0);
    assert_eq!(game.public.players[0].supply.food, food + 3);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn e162_real_saved_food_reserve_must_match_logged_replay() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(2, true);
    assert!(set.definition("E162").is_some());
    let mut hands = vec![vec!["E162".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E162");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 162,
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
            card_id: "E162".into(),
        },
    );
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::Fishing, Detail::None);
    let food = game.public.players[0].supply.food;
    assert!(food > 0);
    assert_eq!(game.public.players[0].supply.wood, 0);
    let transition = game
        .apply_with_decisions(Action {
            space: Space::ClayPit,
            detail: Detail::None,
        })
        .unwrap();
    assert!(matches!(transition, crate::pending::Transition::Paused(_)));
    assert_eq!(game.public.round, 2);
    assert_eq!(game.public.players[0].supply.food, food);
    let pending = game.pending().unwrap();
    assert_eq!(
        crate::round_boundary::opening_offer(pending)
            .unwrap()
            .card_id,
        "E162"
    );
    let before = game.state_hash();
    let respond = |game: &mut Game, resolution: crate::round_boundary::RoundBoundaryResolution| {
        game.resolve_pending_and_resume(crate::pending::PendingResolution::Custom {
            payload: serde_json::to_value(resolution).unwrap(),
        })
    };
    use crate::round_boundary::RoundBoundaryResolution as R;
    assert!(respond(
        &mut game,
        R::AcceptEntrepreneur {
            deposit: false,
            good: Some(Good::Reed)
        }
    )
    .is_err());
    assert!(respond(
        &mut game,
        R::AcceptEntrepreneur {
            deposit: true,
            good: Some(Good::Food)
        }
    )
    .is_err());
    assert_eq!(game.state_hash(), before);
    let mut declined = game.clone();
    respond(&mut declined, R::Decline).unwrap();
    assert_eq!(declined.public.players[0].supply.food, food);
    assert_eq!(crate::round_boundary::entrepreneur_food(&declined, 0), 0);
    respond(
        &mut game,
        R::AcceptEntrepreneur {
            deposit: true,
            good: Some(Good::Reed),
        },
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food - 1);
    assert_eq!(game.public.players[0].supply.wood, 0);
    assert_eq!(game.public.players[0].supply.reed, 1);
    assert_eq!(game.public.card_accumulations[&0]["E162"][&Good::Food], 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    *forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("E162")
        .unwrap()
        .get_mut(&Good::Food)
        .unwrap() = 2;
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved E162 food reserve"), "{error}");

    // A second real round: discard even while stock food is available,
    // choosing another missing resource and never granting the held reed.
    work(&mut game, 0, Space::DayLaborer, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::GrainSeeds, Detail::None);
    let food = game.public.players[0].supply.food;
    assert!(food > 0);
    game.apply_with_decisions(Action {
        space: Space::ClayPit,
        detail: Detail::None,
    })
    .unwrap();
    assert_eq!(game.public.round, 3);
    assert!(game.pending().is_some());
    assert!(respond(
        &mut game,
        R::AcceptEntrepreneur {
            deposit: false,
            good: Some(Good::Reed)
        }
    )
    .is_err());
    respond(
        &mut game,
        R::AcceptEntrepreneur {
            deposit: false,
            good: Some(Good::Stone),
        },
    )
    .unwrap();
    assert_eq!(game.public.players[0].supply.food, food);
    assert_eq!(game.public.players[0].supply.stone, 1);
    assert_eq!(crate::round_boundary::entrepreneur_food(&game, 0), 0);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );
}

#[test]
fn e110_real_saved_wood_reserve_must_match_logged_replay() {
    use crate::breeding::BreedingPlan;
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::harvest::{FeedingPlan, SimpleHarvestDetails};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(2, true);
    assert!(set.definition("E110").is_some());
    let mut hands = vec![vec!["E110".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E110");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 110,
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
            card_id: "E110".into(),
        },
    );
    work(&mut game, 1, Space::Fishing, Detail::None);
    work(&mut game, 0, Space::Forest, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    for round in 2..=4 {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::Fishing, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        if round != 4 {
            work(&mut game, 1, Space::ClayPit, Detail::None);
        }
    }
    let before_wood = game.public.players[0].supply.wood;
    let action = Action {
        space: Space::ClayPit,
        detail: Detail::None,
    };
    let breeding: Vec<_> = game
        .public
        .players
        .iter()
        .map(BreedingPlan::simple)
        .collect();
    let mut declined = game.clone();
    declined
        .apply_with_plans(
            action.clone(),
            Some(vec![FeedingPlan::default(); 2]),
            Some(breeding.clone()),
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert_eq!(declined.public.players[0].supply.wood, before_wood);
    assert_eq!(
        declined
            .public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("E110"))
            .and_then(|goods| goods.get(&Good::Wood)),
        None
    );
    let feeding = vec![
        FeedingPlan {
            e110_deposit_wood: true,
            ..FeedingPlan::default()
        },
        FeedingPlan::default(),
    ];
    game.apply_with_plans(action, Some(feeding), Some(breeding), &SimpleHarvestDetails)
        .unwrap();
    assert_eq!(game.public.round, 5);
    assert_eq!(game.public.players[0].supply.wood, before_wood - 1);
    assert_eq!(game.public.card_accumulations[&0]["E110"][&Good::Wood], 1);
    assert_eq!(
        game.public.players[0].supply.food + declined.public.players[0].begging,
        declined.public.players[0].supply.food + game.public.players[0].begging + 1
    );
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    *forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("E110")
        .unwrap()
        .get_mut(&Good::Wood)
        .unwrap() = 2;
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved E110 wood reserve"), "{error}");
}

#[test]
fn e031_real_saved_reed_reserve_must_match_logged_replay() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(2, true);
    let featured = ["E031", "A001"];
    assert!(featured.iter().all(|id| set.definition(id).is_some()));
    let mut hands = vec![featured.map(str::to_owned).to_vec(), vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && !featured.contains(&card.id.as_str()));
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                5
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 31,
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
    let reserve = |game: &Game| {
        game.public
            .card_accumulations
            .get(&0)
            .and_then(|cards| cards.get("E031"))
            .and_then(|goods| goods.get(&Good::Reed))
            .copied()
            .unwrap_or(0)
    };
    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E031".into(),
        },
    );
    assert_eq!(reserve(&game), 0, "its own play does not count");
    work(&mut game, 1, Space::ClayPit, Detail::None);
    assert_eq!(game.public.round, 2);
    work(&mut game, 0, Space::ReedBank, Detail::None);
    work(&mut game, 1, Space::Forest, Detail::None);
    work(
        &mut game,
        0,
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "A001".into(),
        },
    );
    // This is the existing later-improvement trigger, without changing
    // its separate optional-payment or scoring-cap semantics.
    assert_eq!(reserve(&game), 1);
    assert_eq!(game.public.players[0].bonus_points, 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    *forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("E031")
        .unwrap()
        .get_mut(&Good::Reed)
        .unwrap() = 2;
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved E031 reed reserve"), "{error}");
}

#[test]
fn e027_real_saved_food_reserve_must_match_logged_replay() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Space};

    let set = card_set_for_game(2, true);
    assert!(set.definition("E027").is_some());
    let mut hands = vec![vec!["E027".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "E027");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::MinorImprovement {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 27,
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
        Space::MeetingPlace,
        Detail::PlayMinor {
            card_id: "E027".into(),
        },
    );
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::Fishing, Detail::None);
    work(&mut game, 1, Space::ClayPit, Detail::None);
    for round in 2..=4 {
        assert_eq!(game.public.round, round);
        work(&mut game, 0, Space::Fishing, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        work(&mut game, 0, Space::DayLaborer, Detail::None);
        work(&mut game, 1, Space::ClayPit, Detail::None);
    }
    assert_eq!(game.public.round, 5);
    // Exercise an actual credited reserve, without fixing the timing or
    // owner-choice semantics of the separate E027 implementation gap.
    let stored = game.public.card_accumulations[&0]["E027"][&Good::Food];
    assert!(stored > 0);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    *forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("E027")
        .unwrap()
        .get_mut(&Good::Food)
        .unwrap() = stored + 1;
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved E027 food reserve"), "{error}");
}

#[test]
fn c115_real_saved_reed_reserve_must_match_logged_replay() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game, Improvement, Space};

    let set = card_set_for_game(2, true);
    assert!(set.definition("C115").is_some());
    let mut hands = vec![vec!["C115".to_owned()], vec![]];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut deck = set
            .definitions
            .iter()
            .filter(|card| card.kind == kind && card.id != "C115");
        for (seat, hand) in hands.iter_mut().enumerate() {
            let count = if seat == 0 && kind == CardKind::Occupation {
                6
            } else {
                7
            };
            hand.extend(deck.by_ref().take(count).map(|card| card.id.clone()));
        }
    }
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 115,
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
            card_id: "C115".into(),
        },
    );
    work(&mut game, 1, Space::Forest, Detail::None);
    work(&mut game, 0, Space::ClayPit, Detail::None);
    work(&mut game, 1, Space::Fishing, Detail::None);
    loop {
        assert!(game.public.round <= 4);
        work(&mut game, 0, Space::ClayPit, Detail::None);
        work(&mut game, 1, Space::Forest, Detail::None);
        if game.legal_spaces().contains(&Space::MajorImprovement) {
            break;
        }
        work(&mut game, 0, Space::Fishing, Detail::None);
        work(&mut game, 1, Space::DayLaborer, Detail::None);
    }
    assert!(game.public.players[0].supply.clay >= 2);
    work(
        &mut game,
        0,
        Space::MajorImprovement,
        Detail::Buy {
            improvement: Improvement::Fireplace2,
            instant_bake: 0,
        },
    );
    assert!(game.public.players[0]
        .improvements
        .contains(&Improvement::Fireplace2));
    // Compare the actual reserve created by the current engine without
    // settling the distinct printed-placement and anytime-sow questions.
    assert_eq!(game.public.card_accumulations[&0]["C115"][&Good::Reed], 1);
    assert_eq!(
        Game::load_json(&game.save_json().unwrap()).unwrap().public,
        game.public
    );

    let mut forged = game.clone();
    *forged
        .public
        .card_accumulations
        .get_mut(&0)
        .unwrap()
        .get_mut("C115")
        .unwrap()
        .get_mut(&Good::Reed)
        .unwrap() = 2;
    assert_eq!(forged.state_hash(), game.state_hash());
    assert_ne!(forged.integrity_hash(), game.integrity_hash());
    let error = Game::load_json(&forged.save_json().unwrap()).unwrap_err();
    assert!(error.contains("saved C115 reed reserve"), "{error}");
}
