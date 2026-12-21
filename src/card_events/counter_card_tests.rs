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

/// B021 干し草小屋: the empty-food trigger grows the family exactly once, even
/// though the owner has no free room (the printed no-room family growth).
#[test]
fn b021_empty_food_trigger_grows_family_once_without_a_room() {
    let mut c = counter_ctx(&[]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "4 food start on the card"
    );
    let family_before = c.players[0].family;

    // Four grain utilisations drain the card's four food (1 each).
    for _ in 0..4 {
        worker_action(&mut c, Space::GrainUtilization, None, 5);
    }
    assert_eq!(counter_of(&c, "B021", Good::Food), 0);
    assert_eq!(
        c.players[0].family,
        family_before + 1,
        "the 0-reach must have granted the no-room family growth"
    );

    // A fifth use must not fire the one-time trigger again.
    worker_action(&mut c, Space::GrainUtilization, None, 5);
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
    let mut c = counter_ctx(&[]);
    c.players[0].family = 5;
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "4 food start on the card"
    );
    let family_before = c.players[0].family;

    // Four grain utilisations drain the card's four food; the 0-reach fires
    // the trigger, which can grant nothing at the cap.
    for _ in 0..4 {
        worker_action(&mut c, Space::GrainUtilization, None, 5);
    }
    assert_eq!(counter_of(&c, "B021", Good::Food), 0);
    assert_eq!(
        c.players[0].family, family_before,
        "the growth is unusable at the cap: no member is added"
    );
    assert_eq!(c.players[0].newborns, 0, "no newborn is granted at the cap");

    // Later actions still succeed and the trigger never re-fires.
    worker_action(&mut c, Space::GrainUtilization, None, 5);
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
    let mut c = counter_ctx(&[]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    for _ in 0..4 {
        worker_action(&mut c, Space::GrainUtilization, None, 5);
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
    worker_action(&mut c, Space::GrainUtilization, None, 5);
    assert_eq!(
        c.players[0].family, family_after_drain,
        "the latch persists across worker actions"
    );
}

/// B021 発動条件を満たす場合: one Grain Utilization use (the engine stand-in
/// for the printed 「小麦1以上を入庫するたびに」) takes exactly one food off
/// the card and pays it to the card owner.
#[test]
fn b021_grain_utilization_use_takes_one_card_food_to_the_owner() {
    let mut c = counter_ctx(&[]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    assert_eq!(
        counter_of(&c, "B021", Good::Food),
        4,
        "the on-play placement starts the card at the printed 4 food"
    );
    let owner_food_before = c.players[0].supply.food;
    let family_before = c.players[0].family;

    worker_action(&mut c, Space::GrainUtilization, None, 5);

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
/// reading would watch; the implemented definition (Grain Utilization
/// stand-in for the printed 小麦の入庫) does not fire on it.
#[test]
fn b021_non_trigger_space_leaves_card_and_owner_supply_untouched() {
    let mut c = counter_ctx(&[]);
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
    let mut c = counter_ctx(&[]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    let owner_food_before = c.players[0].supply.food;
    let family_before = c.players[0].family;

    // Three takes stop at one food left: paid out, but no growth yet.
    for taken in 1u32..=3 {
        worker_action(&mut c, Space::GrainUtilization, None, 5);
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
    worker_action(&mut c, Space::GrainUtilization, None, 5);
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
    worker_action(&mut c, Space::GrainUtilization, None, 5);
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

/// B021 対象範囲の境界（所有者限定）: another seat using the same space must
/// not drain the owner's card — the dispatch resolves only the actor's own
/// played cards for `AfterWorkerGainFromCard`.
#[test]
fn b021_other_players_grain_utilization_use_does_not_touch_the_card() {
    let mut c = counter_ctx(&[]);
    c.players[0].supply.grain = 4;
    play_card(&mut c, "B021");
    let owner_food_before = c.players[0].supply.food;
    let other_food_before = c.players[1].supply.food;

    worker_action_as(&mut c, 1, Space::GrainUtilization, None, 5);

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

/// B021 タイミングの前後: a Grain Utilization use while B021 is still in
/// hand must not retroactively take anything; playing the card afterwards
/// starts the counter at the printed 4 food, and only then does a use pay.
#[test]
fn b021_grain_utilization_use_before_play_does_not_retroactively_trigger() {
    let mut c = counter_ctx(&[]);
    c.players[0].supply.grain = 4;
    let owner_food_before = c.players[0].supply.food;

    worker_action(&mut c, Space::GrainUtilization, None, 5);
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

    worker_action(&mut c, Space::GrainUtilization, None, 5);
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

    let mut c = counter_ctx(&[]);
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
    let seat0_occs = occs.drain(0..7).collect::<Vec<_>>();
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
fn b021_real_game_play_pays_exactly_three_wood() {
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

/// E110 歯医者: the feeding phase grants one food per wood standing on the
/// card, and the wood itself stays.
#[test]
fn e110_grants_food_per_wood_and_keeps_the_wood() {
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
    // The optional harvest placement adds one wood first, so the feeding
    // gain reads 3 seeded + 1 placed = 4 wood -> 4 food.
    assert_eq!(c.players[0].supply.food, 4, "one food per wood on the card");
    assert_eq!(counter_of(&c, "E110", Good::Wood), 4, "the wood stays put");
}

/// E162 起業家: with food in the supply the round start moves one onto the
/// card and grants a missing building resource.
#[test]
fn e162_moves_food_then_grants_a_missing_building_resource() {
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
    assert_eq!(c.players[0].supply.food, 1, "one food moved to the card");
    assert_eq!(counter_of(&c, "E162", Good::Food), 1);
    assert_eq!(
        (
            c.players[0].supply.wood,
            c.players[0].supply.clay,
            c.players[0].supply.reed,
            c.players[0].supply.stone
        ),
        (1, 0, 0, 0),
        "one missing building resource gained (wood, the first empty slot)"
    );

    // No food in the supply but food on the card: the discard branch fires.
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
        0,
        "the card's food was discarded"
    );
    assert_eq!(c2.players[0].supply.wood, 1, "the resource still arrives");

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
    play_card(&mut c, "FILLER_OCC");
    assert_eq!(
        counter_of(&c, "E031", Good::Reed),
        1,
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
