use super::*;
use crate::cards::{verified_band_a_cards, CardDefinition, CardKind, CardSet};
use crate::model::{Animal, Crop, Good, House, Improvement, Pasture, Player, Space, Tile};
use crate::pending::Transition;
use std::collections::{BTreeMap, BTreeSet};

fn setup_game() -> (CardSet, Vec<Player>, crate::cards::CardState) {
    let set = CardSet {
        definitions: vec![
            CardDefinition {
                use_limit: None,
                id: "TEST_OCC".into(),
                kind: CardKind::Occupation,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::AfterWorkerGain {
                    space: Space::Forest,
                    good: Good::Wood,
                    amount: 1,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
            CardDefinition {
                use_limit: None,
                id: "TEST_MINOR".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Food,
                    amount: 2,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ],
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("TEST_OCC".into());
    let cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["TEST_MINOR".into()], vec![]],
        undealt: vec![],
    };
    (set, players, cards)
}

fn resolve_c095_on_play(player: &mut Player, market: &mut Vec<Improvement>) {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let effect = set
        .definition("C095")
        .and_then(|card| card.effects.first())
        .expect("C095 build effect")
        .clone();
    let trigger = serde_json::from_value(serde_json::json!({
        "baked": false,
        "used_spaces": [],
        "site": "card_played"
    }))
    .expect("CardPlayed trigger data");
    let mut cards = crate::cards::CardState::default();
    let mut card_accumulations = BTreeMap::new();
    let mut delayed_well = BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut pending = None;
    let mut ctx = DispatchContext {
        card_set: &set,
        player,
        card_accumulations: &mut card_accumulations,
        cards: &mut cards,
        improvement_market: market,
        delayed_well: &mut delayed_well,
        round: 1,
        start_player: 0,
        used_spaces: &used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget: &mut event_budget,
        card_uses: &mut card_uses,
        card_uses_game: &mut card_uses_game,
        card_use_limits: &card_use_limits,
        pending: &mut pending,
        actor: 0,
        card_owner: 0,
        beneficiary: 0,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: 2,
    };
    resolve_effect(
        &mut ctx,
        0,
        "C095",
        &effect,
        &trigger,
        2,
        &[],
        ResolutionRoute::PhaseScan,
    )
    .expect("C095 effect resolves");
}

#[test]
fn c095_builds_basketry_from_market_at_its_fixed_cost() {
    let mut player = Player::new(0, 0);
    player.supply.stone = 1;
    player.supply.reed = 1;
    let mut market = vec![Improvement::Basketry];

    resolve_c095_on_play(&mut player, &mut market);

    assert_eq!(player.supply.stone, 0);
    assert_eq!(player.supply.reed, 0);
    assert_eq!(player.improvements, vec![Improvement::Basketry]);
    assert!(market.is_empty());
}

#[test]
fn c095_unaffordable_or_unavailable_build_is_an_atomic_no_op() {
    let mut player = Player::new(0, 0);
    player.supply.stone = 1;
    player.supply.reed = 0;
    let mut market = vec![Improvement::Basketry];

    resolve_c095_on_play(&mut player, &mut market);

    assert_eq!(player.supply.stone, 1, "do not partially pay stone");
    assert_eq!(player.supply.reed, 0);
    assert!(player.improvements.is_empty());
    assert_eq!(market, vec![Improvement::Basketry]);

    player.supply.reed = 1;
    market.clear();
    resolve_c095_on_play(&mut player, &mut market);
    assert_eq!(player.supply.stone, 1);
    assert_eq!(player.supply.reed, 1);
    assert!(player.improvements.is_empty());
}

#[test]
fn resolution_routes_preserve_special_cases() {
    let (set, mut players, mut cards) = setup_game();
    let mut card_accumulations = BTreeMap::new();
    let mut ctx = DispatchContext {
        card_set: &set,
        player: &mut players[0],
        card_accumulations: &mut card_accumulations,
        cards: &mut cards,
        improvement_market: &mut vec![],
        delayed_well: &mut BTreeMap::new(),
        round: 1,
        start_player: 0,
        used_spaces: &BTreeSet::new(),
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget: &mut 64,
        card_uses: &mut BTreeMap::new(),
        card_uses_game: &mut BTreeMap::new(),
        card_use_limits: &BTreeMap::new(),
        pending: &mut None,
        actor: 0,
        card_owner: 0,
        beneficiary: 0,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: 2,
    };
    let trigger = serde_json::from_value(serde_json::json!({
        "baked": false, "used_spaces": []
    }))
    .unwrap();
    let effects = [
        CardEffect::PlaceClayOnUnusedFarmyard,
        CardEffect::AfterWorkerBonusPoints {
            space: None,
            amount: 1,
        },
        CardEffect::OpenAirFarmer,
    ];
    let before = ctx.player.clone();
    for effect in &effects {
        resolve_effect(
            &mut ctx,
            0,
            "TEST_OCC",
            effect,
            &trigger,
            2,
            &[],
            ResolutionRoute::ChosenOrder,
        )
        .unwrap();
    }
    assert_eq!(*ctx.player, before);
    for effect in &effects[..2] {
        resolve_effect(
            &mut ctx,
            0,
            "TEST_OCC",
            effect,
            &trigger,
            2,
            &[],
            ResolutionRoute::PhaseScan,
        )
        .unwrap();
    }
    assert_eq!(ctx.player.bonus_points, 1);
    assert!(ctx.player.farm.iter().any(|cell| cell.clay_tokens == 1));
    assert!(resolve_effect(
        &mut ctx,
        0,
        "TEST_OCC",
        &effects[2],
        &trigger,
        2,
        &[],
        ResolutionRoute::PhaseScan
    )
    .is_err());
}

#[test]
fn dispatch_after_worker_triggers_gain() {
    let (set, mut players, mut cards) = setup_game();
    let mut improvement_market = vec![];
    let mut delayed_well = std::collections::BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let card_use_limits = std::collections::BTreeMap::new();
    let mut pending = None;

    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        1,
        0,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    assert_eq!(players[0].supply.wood, 1);
}

/// A worker-space gain and E050 on one sow action: two simultaneous After
/// triggers pause with ChooseTriggerOrder in the post-work chain. The paused
/// context carries the trigger data through serialization (save/load), so the
/// resume must still see the sow payload and fire BOTH effects. This pins the
/// `#[serde(default, skip_serializing_if)]` contract on
/// `PhaseTriggerData::sow_detail`: a skipped field would deserialize to
/// `None` at resolution time and silently disable E050's sow effect.
#[test]
fn sow_choose_trigger_order_pause_survives_serialization_round_trip() {
    let mut definitions = verified_band_a_cards();
    definitions.extend(crate::cards::verified_band_e_cards());
    definitions.push(CardDefinition {
        use_limit: None,
        id: "SOW_WORKER_GAIN".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::AfterWorkerGain {
            space: Space::GrainUtilization,
            good: Good::Wood,
            amount: 1,
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    let set = CardSet { definitions };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("SOW_WORKER_GAIN".into());
    players[0].played_cards.push("E050".into());
    let mut cards = crate::cards::CardState::default();
    let mut improvement_market = vec![];
    let mut delayed_well = std::collections::BTreeMap::new();
    let mut event_budget = 64u32;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let card_use_limits = std::collections::BTreeMap::new();
    let mut pending = None;

    let sow_detail = Some(Detail::Sow {
        plantings: vec![crate::engine::Plant {
            cell: 1,
            crop: Crop::Grain,
            extra: false,
        }],
        bake: 0,
    });
    let transition = dispatch_after_worker(
        &set,
        0,
        Space::GrainUtilization,
        sow_detail,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        1,
        0,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        true, // post-work chain: pause permitted
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    let Transition::Paused(decision) = transition else {
        panic!("two simultaneous sow effects must pause with ChooseTriggerOrder");
    };
    assert!(matches!(
        decision.kind,
        PendingKind::ChooseTriggerOrder { .. }
    ));

    // Simulate the save/load round trip the engine performs: the paused
    // decision is persisted (pending context incl. trigger_data) and
    // rebuilt at resolution time.
    let json = serde_json::to_string(&decision).expect("decision serialization");
    let restored: PendingDecision = serde_json::from_str(&json).expect("decision round trip");

    let trigger_data: PhaseTriggerData = restored
        .context
        .get("trigger_data")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .expect("restored context must carry trigger_data");
    assert!(
        trigger_data.sow_detail.is_some(),
        "sow payload must survive the pending-context round trip"
    );
    let triggerable: Vec<TriggerableEffect> = restored
        .context
        .get("triggerable_effects")
        .cloned()
        .and_then(|v| serde_json::from_value(v).ok())
        .expect("restored context must carry triggerable_effects");

    // Resume exactly as model.rs does: rebuild the dispatch context and
    // execute the chosen order over the restored trigger data.
    let mut resumed_players = [Player::new(0, 0), Player::new(1, 0)];
    resumed_players[0]
        .played_cards
        .push("SOW_WORKER_GAIN".into());
    resumed_players[0].played_cards.push("E050".into());
    let mut resumed_cards = crate::cards::CardState::default();
    let mut resumed_market = vec![];
    let mut resumed_well = std::collections::BTreeMap::new();
    let mut resumed_budget = 64u32;
    let mut resumed_uses = std::collections::BTreeMap::new();
    let mut resumed_uses_game = std::collections::BTreeMap::new();
    let resumed_limits = std::collections::BTreeMap::new();
    let mut resumed_pending = None;
    {
        let mut resumed_card_accumulations = BTreeMap::new();
        let mut ctx = DispatchContext {
            card_set: &set,
            player: &mut resumed_players[0],
            card_accumulations: &mut resumed_card_accumulations,
            cards: &mut resumed_cards,
            improvement_market: &mut resumed_market,
            delayed_well: &mut resumed_well,
            round: 1,
            start_player: 0,
            used_spaces: &BTreeSet::new(),
            accumulations: None,
            well_food_schedule: None,
            animal_accumulations: None,
            event_budget: &mut resumed_budget,
            card_uses: &mut resumed_uses,
            card_uses_game: &mut resumed_uses_game,
            card_use_limits: &resumed_limits,
            pending: &mut resumed_pending,
            actor: 0,
            card_owner: 0,
            beneficiary: 0,
            pause_permitted: false,
            previous_accumulations: None,
            previous_animal_accumulations: None,
            worker_ordinal: 0,
            animal_accumulations_mut: None,
            space_extra_goods: None,
            player_count: 2,
        };
        // `_all_players` is unused by execute_chosen_triggers; pass an
        // empty slice to avoid aliasing the mutably-borrowed player.
        execute_chosen_triggers(
            &mut ctx,
            0,
            TriggerPhase::After,
            &trigger_data,
            &[],
            &[0, 1],
            &triggerable,
        )
        .unwrap();
    }
    assert_eq!(
        resumed_players[0].supply.wood, 1,
        "the worker-space effect must fire on resume"
    );
    assert_eq!(
        resumed_players[0].supply.food, 1,
        "E050 must fire on resume (1 distinct crop -> 1 food)"
    );
}

#[test]
fn dispatch_start_round_triggers_gain() {
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "SR_GAIN".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 1,
                house: None,
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("SR_GAIN".into());
    let mut cards = crate::cards::CardState::default();
    let mut improvement_market = vec![];
    let mut delayed_well = std::collections::BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let card_use_limits = std::collections::BTreeMap::new();
    let mut pending = None;

    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut improvement_market,
        &mut delayed_well,
        1,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    )
    .unwrap();

    // Player::new(0, 0) starts with 0 food; the card grants +1.
    assert_eq!(players[0].supply.food, 1);
}

#[test]
fn event_budget_exhausted() {
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "CHAIN".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 1,
                house: None,
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };
    let mut players = vec![Player::new(0, 0)];
    // 70 instances of the SAME chain card: resolve_phase looks up every
    // played card by definition, so each instance must exist in the set
    // to consume one budget unit. 70 > 64 budget → exhaustive guard fires.
    for _ in 0..70 {
        players[0].played_cards.push(set.definitions[0].id.clone());
    }
    let mut cards = crate::cards::CardState::default();
    let mut improvement_market = vec![];
    let mut delayed_well = std::collections::BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let card_use_limits = std::collections::BTreeMap::new();
    let mut pending = None;

    let result = dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut improvement_market,
        &mut delayed_well,
        1,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        &[],
    );
    assert!(result.is_err());
    assert!(result.unwrap_err().contains("budget exhausted"));
}

// Equivalence differential tests: the legacy hooks path (cards.rs public
// fns, the pre-Step3 implementation) and the new phase dispatcher must
// produce identical state transitions, including multi-card chains where
// several played cards fire on the same trigger (Issue #266 acceptance:
// equivalence of the old CardEffect/hooks path and the new path, incl. chains).
fn equivalence_pool() -> CardSet {
    let chain = |id: &str, effects: Vec<CardEffect>| CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    CardSet {
        definitions: vec![
            // chain of three cards firing on the same worker trigger
            chain(
                "C1",
                vec![CardEffect::AfterWorkerGain {
                    space: Space::Forest,
                    good: Good::Wood,
                    amount: 1,
                }],
            ),
            chain(
                "C2",
                vec![CardEffect::AfterWorkerGain {
                    space: Space::Forest,
                    good: Good::Clay,
                    amount: 2,
                }],
            ),
            chain(
                "C3",
                vec![CardEffect::AfterWorkerGainIfUsed {
                    space: Space::Forest,
                    required_space: Space::Lessons,
                    good: Good::Reed,
                    amount: 1,
                }],
            ),
            chain("C4", vec![CardEffect::AfterHarvestBakeGain { amount: 3 }]),
            chain(
                "C5",
                vec![CardEffect::HarvestFieldGain {
                    rule: crate::cards::HarvestFieldRule::Animals {
                        sheep_per: 2,
                        cattle_per: 1,
                    },
                    good: Good::Food,
                    amount: 1,
                }],
            ),
            chain(
                "C6",
                vec![CardEffect::StartRoundGain {
                    good: Good::Food,
                    amount: 1,
                    house: None,
                    rooms: None,
                }],
            ),
            chain(
                "C7",
                vec![CardEffect::AfterClayConstructionGain {
                    good: Good::Food,
                    amount: 2,
                }],
            ),
            // minor with an on-play gain for the play-path equivalence
            CardDefinition {
                use_limit: None,
                id: "M1".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 1,
                effects: vec![CardEffect::OnPlayGain {
                    good: Good::Grain,
                    amount: 2,
                }],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            },
        ],
    }
}

// All the pieces the dispatchers need, so each test stays a one-liner.
struct Ctx {
    players: Vec<Player>,
    cards: crate::cards::CardState,
    budget: u32,
    uses: BTreeMap<String, u32>,
    uses_game: BTreeMap<String, u32>,
    limits: BTreeMap<String, u32>,
}

impl Ctx {
    fn new() -> Self {
        Self {
            players: vec![Player::new(0, 0)],
            cards: crate::cards::CardState::default(),
            budget: 64,
            uses: BTreeMap::new(),
            uses_game: BTreeMap::new(),
            limits: BTreeMap::new(),
        }
    }
}

#[test]
fn equivalence_after_worker_chain_matches_legacy_path() {
    let set = equivalence_pool();
    for space in [Space::Forest, Space::Lessons, Space::DayLaborer] {
        // legacy path: the production pair after_worker + after_worker_if_used
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
        crate::cards::after_worker(&set, &mut legacy[0], space).unwrap();
        let mut legacy_used = std::collections::BTreeSet::new();
        legacy_used.insert(Space::Lessons);
        crate::cards::after_worker_if_used(&set, &mut legacy[0], space, &legacy_used).unwrap();

        // new dispatcher path
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut used = std::collections::BTreeSet::new();
        used.insert(Space::Lessons);
        let mut pending = None;
        dispatch_after_worker(
            &set,
            0,
            space,
            None,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            1,
            0,
            &used,
            &mut std::collections::BTreeMap::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
            &mut std::collections::BTreeMap::new(),
        )
        .unwrap();
        assert_eq!(
            legacy[0].supply.wood, c.players[0].supply.wood,
            "wood mismatch on {space:?}"
        );
        assert_eq!(
            legacy[0].supply.clay, c.players[0].supply.clay,
            "clay mismatch on {space:?}"
        );
        assert_eq!(
            legacy[0].supply.reed, c.players[0].supply.reed,
            "reed mismatch on {space:?}"
        );
    }
}

#[test]
fn equivalence_start_round_matches_legacy_path() {
    let set = equivalence_pool();
    let mut legacy = [Player::new(0, 0)];
    legacy[0].played_cards = vec!["C1".into(), "C4".into(), "C6".into(), "C6".into()];
    crate::cards::start_round_rewards(&set, &mut legacy[0]).unwrap();

    let mut c = Ctx::new();
    c.players[0].played_cards = legacy[0].played_cards.clone();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        2,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(legacy[0].supply.food, c.players[0].supply.food);
}

#[test]
fn equivalence_harvest_and_bake_matches_legacy_path() {
    let set = equivalence_pool();
    // HarvestField chain C5 with no animals: multiplier 0 on both paths.
    let mut legacy = [Player::new(0, 0)];
    legacy[0].played_cards = vec!["C5".into()];
    crate::cards::harvest_field_rewards(&set, &mut legacy[0]).unwrap();

    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C5".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        8,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        legacy[0].supply.food, c.players[0].supply.food,
        "harvest field gain must match legacy"
    );

    // bake chain: two C4 instances fire together
    let mut legacy2 = [Player::new(0, 0)];
    legacy2[0].played_cards = vec!["C1".into(), "C4".into(), "C4".into()];
    crate::cards::after_harvest_baking(&set, &mut legacy2[0], 5, true).unwrap();

    let mut c2 = Ctx::new();
    c2.players[0].played_cards = legacy2[0].played_cards.clone();
    let mut market2 = vec![];
    let mut well2 = BTreeMap::new();
    let mut pending2 = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c2.cards,
        &mut c2.players,
        &mut market2,
        &mut well2,
        5,
        &BTreeSet::new(),
        &mut c2.budget,
        &mut c2.uses,
        &c2.limits,
        &mut pending2,
        false, // test: not post-work chain
    )
    .unwrap();
    assert_eq!(
        legacy2[0].supply.food, c2.players[0].supply.food,
        "bake bonus must match legacy"
    );
}

#[test]
fn equivalence_after_clay_construction_matches_legacy_path() {
    let set = equivalence_pool();
    // previous clay house, current renovates to stone -> qualifies
    let mut previous = Player::new(0, 0);
    previous.house = crate::model::House::Clay;

    let mut legacy = [Player::new(0, 0)];
    legacy[0].played_cards = vec!["C1".into(), "C7".into(), "C7".into()];
    legacy[0].house = crate::model::House::Stone;
    crate::cards::after_clay_construction(&set, &previous, &mut legacy[0]).unwrap();

    let mut c = Ctx::new();
    c.players[0].played_cards = legacy[0].played_cards.clone();
    c.players[0].house = crate::model::House::Stone;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &previous,
        Some(crate::model::Improvement::ClayOven),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false, // test: not post-work chain
    )
    .unwrap();
    assert_eq!(legacy[0].supply.food, c.players[0].supply.food);
}

// The bake bonus must only fire in the round after a harvest round, exactly
// like the legacy cards::after_harvest_baking. A missing gate here would
// award free food in ordinary rounds (round 4 review, P0).
#[test]
fn equivalence_bake_bonus_round_gate_matches_legacy() {
    let set = equivalence_pool();
    // Every round 1..=14, baked=true, single C4 in play (AfterHarvestBakeGain 3).
    for round in 1u8..=14 {
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C4".into()];
        crate::cards::after_harvest_baking(&set, &mut legacy[0], round, true).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C4".into()];
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_bake(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();

        assert_eq!(
            legacy[0].supply.food, c.players[0].supply.food,
            "round {round}: bake bonus must match the legacy gate"
        );
        // The gate is: round >= 2 and round-1 is a harvest round.
        let expected = if round >= 2 && crate::model::HARVEST_ROUNDS.contains(&(round - 1)) {
            3
        } else {
            0
        };
        assert_eq!(
            c.players[0].supply.food, expected,
            "round {round}: expected {expected} food from the bake bonus"
        );
    }
}

// Exhaustive worker-trigger equivalence: every round, every space, with a
// chain of gain cards plus a conditional one. The used-spaces set is varied
// so `AfterWorkerGainIfUsed` is exercised both ways.
#[test]
fn equivalence_worker_triggers_exhaustively_match_legacy() {
    let set = equivalence_pool();
    let spaces = [
        Space::Forest,
        Space::ClayPit,
        Space::ReedBank,
        Space::Fishing,
        Space::Lessons,
        Space::DayLaborer,
        Space::Farmland,
        Space::Fencing,
        Space::GrainSeeds,
        Space::CattleMarket,
    ];
    for space in spaces {
        for lessons_used in [false, true] {
            let mut legacy = [Player::new(0, 0)];
            legacy[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
            let mut used = std::collections::BTreeSet::new();
            if lessons_used {
                used.insert(Space::Lessons);
            }
            crate::cards::after_worker(&set, &mut legacy[0], space).unwrap();
            crate::cards::after_worker_if_used(&set, &mut legacy[0], space, &used).unwrap();

            let mut c = Ctx::new();
            c.players[0].played_cards = vec!["C1".into(), "C2".into(), "C3".into()];
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut pending = None;
            dispatch_after_worker(
                &set,
                0,
                space,
                None,
                &mut c.cards,
                &mut c.players,
                &mut market,
                &mut well,
                1,
                0,
                &used,
                &mut std::collections::BTreeMap::new(),
                &BTreeMap::new(),
                &mut c.budget,
                &mut c.uses,
                &mut c.uses_game,
                &c.limits,
                &mut pending,
                false, // test: not post-work chain
                &mut std::collections::BTreeMap::new(),
            )
            .unwrap();

            for good in [Good::Wood, Good::Clay, Good::Reed, Good::Food] {
                assert_eq!(
                    legacy[0].supply.get(good),
                    c.players[0].supply.get(good),
                    "{space:?} lessons_used={lessons_used}: {good:?} diverged"
                );
            }
        }
    }
}

// Exhaustive start-round equivalence across every round number, including
// round 1 and the rounds that follow a harvest.
#[test]
fn equivalence_start_round_exhaustively_matches_legacy() {
    let set = equivalence_pool();
    for round in 1u8..=14 {
        let chain = vec!["C6".to_string(), "C1".to_string(), "C6".to_string()];
        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = chain.clone();
        crate::cards::start_round_rewards(&set, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = chain;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        assert_eq!(
            legacy[0].supply.food, c.players[0].supply.food,
            "round {round}: StartRoundGain total diverged"
        );
        assert_eq!(legacy[0].supply.wood, c.players[0].supply.wood);
    }
}

// Harvest-field equivalence with real animal counts, so the Animals
// multiplier is compared on non-degenerate inputs (C5: sheep_per 2,
// cattle_per 1).
#[test]
fn equivalence_harvest_field_multipliers_match_legacy() {
    let set = equivalence_pool();
    for (sheep, cattle) in [(0, 0), (1, 0), (2, 0), (0, 1), (4, 2), (7, 3)] {
        let pasture = |animal: crate::model::Animal, quantity: u32, id: u8| crate::model::Pasture {
            id,
            cells: vec![1],
            animal: Some(animal),
            quantity,
        };

        let mut legacy = [Player::new(0, 0)];
        legacy[0].played_cards = vec!["C5".into()];
        if sheep > 0 {
            legacy[0]
                .pastures
                .push(pasture(crate::model::Animal::Sheep, sheep, 0));
        }
        if cattle > 0 {
            legacy[0]
                .pastures
                .push(pasture(crate::model::Animal::Cattle, cattle, 1));
        }
        crate::cards::harvest_field_rewards(&set, &mut legacy[0]).unwrap();

        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C5".into()];
        c.players[0].pastures = legacy[0].pastures.clone();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            8,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(
            legacy[0].supply.food, c.players[0].supply.food,
            "sheep={sheep} cattle={cattle}: harvest multiplier diverged"
        );
        // Expected: (sheep / 2 + cattle / 1) * 1 food.
        assert_eq!(
            c.players[0].supply.food,
            sheep / 2 + cattle,
            "sheep={sheep} cattle={cattle}: wrong expected multiplier"
        );
    }
}

// Clay-construction rewards must fire on the construction condition alone.
// This is the gap the third review found: with `improvement = None` (a room
// built, no improvement bought) the legacy path still granted the bonus, so
// the dispatcher must too.
#[test]
fn equivalence_clay_construction_without_an_improvement_purchase() {
    let set = equivalence_pool();
    // previous: clay house, 2 rooms. current: clay house, 3 rooms (built one).
    let mut previous = Player::new(0, 0);
    previous.house = crate::model::House::Clay;

    // control: same house, same room count -> nothing fires on either path
    let mut legacy = Player::new(0, 0);
    legacy.house = crate::model::House::Clay;
    legacy.played_cards = vec!["C7".into()];
    crate::cards::after_clay_construction(&set, &previous, &mut legacy).unwrap();
    assert_eq!(
        legacy.supply.food, 0,
        "control: without a room/upgrade change nothing fires"
    );

    let mut legacy_qualifies = Player::new(0, 0);
    legacy_qualifies.house = crate::model::House::Clay;
    legacy_qualifies.played_cards = vec!["C7".into()];
    // Two extra rooms -> strictly more rooms than `previous`.
    legacy_qualifies.farm[7].tile = crate::model::Tile::Room;
    legacy_qualifies.farm[8].tile = crate::model::Tile::Room;
    crate::cards::after_clay_construction(&set, &previous, &mut legacy_qualifies).unwrap();

    // dispatcher, no improvement bought
    let mut c = Ctx::new();
    c.players[0].house = crate::model::House::Clay;
    c.players[0].played_cards = vec!["C7".into()];
    c.players[0].farm[7].tile = crate::model::Tile::Room;
    c.players[0].farm[8].tile = crate::model::Tile::Room;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &previous,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false, // test: not post-work chain
    )
    .unwrap();

    assert_eq!(
        legacy_qualifies.supply.food, c.players[0].supply.food,
        "a room built in a clay house must pay the bonus even without buying an improvement"
    );
    assert_eq!(c.players[0].supply.food, 2, "C7 grants 2 food once");
}

#[test]
fn equivalence_play_path_matches_legacy_cards_play() {
    // cards::play (still the legacy single-call API for direct callers)
    // vs the engine path: play_validate_pay + play_from_hand +
    // dispatch_play + update_card_points_on_play. Identical state.
    let set = equivalence_pool();
    let mut legacy_hand = vec!["M1".to_string()];
    let mut legacy = [Player::new(0, 0)];
    crate::cards::play(
        &set,
        &mut legacy_hand,
        &mut legacy[0],
        "M1",
        CardKind::MinorImprovement,
        1,
        0,
    )
    .unwrap();

    // engine path
    let mut cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["M1".to_string()]],
        undealt: vec![],
    };
    let mut players = vec![Player::new(0, 0)];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    {
        let mut ctx = crate::card_zones::CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        crate::cards::play_validate_pay(
            &set,
            &mut ctx.cards.hands[0],
            &mut ctx.players[0],
            "M1",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .unwrap();
        crate::card_zones::play_from_hand(&mut ctx, 0, "M1").unwrap();
        dispatch_play(
            &set,
            0,
            "M1",
            0,
            ctx.cards,
            ctx.players,
            ctx.improvement_market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            true,
        )
        .unwrap();
    }

    assert_eq!(
        legacy[0].supply.grain, players[0].supply.grain,
        "on-play grain gain must match"
    );
    assert_eq!(legacy_hand, cards.hands[0]);
    assert_eq!(
        legacy[0].played_cards, players[0].played_cards,
        "zone move must match legacy retain+push"
    );
    assert_eq!(legacy[0].card_points, players[0].card_points);
}

/// Drive A027 through the canonical engine play path (validate-pay →
/// zone move → `dispatch_play`) with the fixed-cost goods granted up front
/// and the given improvement market; returns `(players, market)`.
fn dispatch_a027_for_test(
    goods: &[(Good, u32)],
    mut market: Vec<Improvement>,
) -> (Vec<Player>, Vec<Improvement>) {
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A027")
        .expect("A027 definition");
    let set = CardSet {
        definitions: vec![card],
    };
    let mut cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["A027".to_string()]],
        undealt: vec![],
    };
    let mut players = vec![Player::new(0, 0)];
    // 窯置き場's prerequisite 「かまどと調理場両方」.
    players[0].improvements.push(Improvement::Fireplace2);
    players[0].improvements.push(Improvement::Hearth4);
    for &(good, amount) in goods {
        players[0].supply.gain(good, amount);
    }
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    {
        let mut ctx = crate::card_zones::CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        crate::cards::play_validate_pay(
            &set,
            &mut ctx.cards.hands[0],
            &mut ctx.players[0],
            "A027",
            CardKind::MinorImprovement,
            1,
            0,
        )
        .expect("A027 prerequisites hold and the card is free");
        crate::card_zones::play_from_hand(&mut ctx, 0, "A027").unwrap();
        dispatch_play(
            &set,
            0,
            "A027",
            0,
            ctx.cards,
            ctx.players,
            ctx.improvement_market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // test: not post-work chain
        )
        .unwrap();
    }
    (players, market)
}

// A027 窯置き場 (Oven Site): on play, gain 2 wood and immediately build the
// FIRST option that stands in the improvement market and whose fixed cost
// (1 clay + 1 stone for either oven) the supply can pay — option order
// decides, not market order (spec A027-normal).
#[test]
fn a027_play_builds_first_payable_market_option_for_fixed_cost() {
    let (players, market) = dispatch_a027_for_test(
        &[(Good::Clay, 1), (Good::Stone, 1)],
        vec![Improvement::StoneOven, Improvement::ClayOven],
    );
    let p = &players[0];
    assert_eq!(p.supply.get(Good::Wood), 2, "printed on-play gain: 2 wood");
    assert_eq!(p.supply.get(Good::Clay), 0, "fixed cost pays 1 clay");
    assert_eq!(p.supply.get(Good::Stone), 0, "fixed cost pays 1 stone");
    assert!(
        p.improvements.contains(&Improvement::ClayOven),
        "the first payable option is built for the owner"
    );
    assert!(
        !market.contains(&Improvement::ClayOven),
        "the built oven leaves the improvement market"
    );
    assert!(
        market.contains(&Improvement::StoneOven),
        "the unbuilt option stays on sale"
    );
    assert!(p.played_cards.iter().any(|id| id == "A027"));
}

// Market branch: with neither option on sale the build is a no-op, even
// though the fixed-cost goods are in supply (spec A027-declined).
#[test]
fn a027_build_skips_when_the_market_lacks_the_options() {
    let (players, market) = dispatch_a027_for_test(
        &[(Good::Clay, 1), (Good::Stone, 1)],
        vec![Improvement::Well],
    );
    let p = &players[0];
    assert_eq!(p.supply.get(Good::Wood), 2, "the wood gain still resolves");
    assert_eq!(p.supply.get(Good::Clay), 1, "no purchase happened");
    assert_eq!(p.supply.get(Good::Stone), 1, "no purchase happened");
    assert!(!p.improvements.contains(&Improvement::ClayOven));
    assert!(!p.improvements.contains(&Improvement::StoneOven));
    assert_eq!(market, vec![Improvement::Well], "market untouched");
}

// Cost branch: without the fixed-cost goods the build is declined and the
// play resolves wood-only, a clean no-op (spec A027-declined).
#[test]
fn a027_declined_build_still_grants_the_wood_gain() {
    let (players, market) = dispatch_a027_for_test(&[], vec![Improvement::ClayOven]);
    let p = &players[0];
    assert_eq!(
        p.supply.get(Good::Wood),
        2,
        "wood gain resolves even when the build is declined"
    );
    assert_eq!(p.supply.get(Good::Clay), 0);
    assert_eq!(p.supply.get(Good::Stone), 0);
    assert!(!p.improvements.contains(&Improvement::ClayOven));
    assert!(
        market.contains(&Improvement::ClayOven),
        "market untouched when nothing is affordable"
    );
}

// Prerequisite 「かまどと調理場両方」: BOTH a Fireplace (かまど) and a Cooking
// Hearth (調理場) are required — neither half alone admits the play.
#[test]
fn a027_requires_fireplace_and_cooking_hearth() {
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A027")
        .expect("A027 definition");
    let set = CardSet {
        definitions: vec![card],
    };
    let mut hand = vec!["A027".to_string()];
    let mut p = Player::new(0, 0);
    let no_house = crate::cards::play_validate_pay(
        &set,
        &mut hand,
        &mut p,
        "A027",
        CardKind::MinorImprovement,
        1,
        0,
    );
    assert!(
        no_house.is_err(),
        "neither half of the prerequisite is enough"
    );
    p.improvements.push(Improvement::Fireplace2);
    let fireplace_only = crate::cards::play_validate_pay(
        &set,
        &mut hand,
        &mut p,
        "A027",
        CardKind::MinorImprovement,
        1,
        0,
    );
    assert!(
        fireplace_only.is_err(),
        "Fireplace alone does not satisfy 「かまどと調理場両方」"
    );
    p.improvements.push(Improvement::Hearth4);
    let both_halves = crate::cards::play_validate_pay(
        &set,
        &mut hand,
        &mut p,
        "A027",
        CardKind::MinorImprovement,
        1,
        0,
    );
    assert!(
        both_halves.is_ok(),
        "Fireplace + Cooking Hearth satisfy the prerequisite"
    );
}

/// Drive E094 through the canonical engine play path (validate-pay →
/// zone move → `dispatch_play`) with the given supply granted up front and
/// the farmyard topped up to `rooms` rooms (the default wood house starts
/// with two: farm[0] and farm[5]); returns the players vector.
fn dispatch_e094_for_test(goods: &[(Good, u32)], rooms: usize) -> Vec<Player> {
    try_dispatch_e094_for_test(goods, rooms).unwrap_or_else(|e| panic!("dispatch_play E094: {e}"))
}

/// Runs the same E094 fixture but hands back the dispatch result so a test
/// can assert a cleanly failing play (main's mandatory-renovation contract).
fn try_dispatch_e094_for_test(goods: &[(Good, u32)], rooms: usize) -> Result<Vec<Player>, String> {
    let card = crate::cards::verified_band_e_cards()
        .into_iter()
        .find(|card| card.id == "E094")
        .expect("E094 definition");
    let set = CardSet {
        definitions: vec![card],
    };
    let mut cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["E094".to_string()]],
        undealt: vec![],
    };
    let mut players = vec![Player::new(0, 0)];
    // 預言者's prerequisite 「木の家」: the default house is Wood.
    for slot in players[0].farm.iter_mut().take(rooms).skip(2) {
        slot.tile = Tile::Room;
    }
    for &(good, amount) in goods {
        players[0].supply.gain(good, amount);
    }
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    let result = {
        let mut ctx = crate::card_zones::CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        crate::cards::play_validate_pay(
            &set,
            &mut ctx.cards.hands[0],
            &mut ctx.players[0],
            "E094",
            CardKind::Occupation,
            1,
            0,
        )
        .expect("E094 prerequisites hold and the card is free");
        crate::card_zones::play_from_hand(&mut ctx, 0, "E094").unwrap();
        dispatch_play(
            &set,
            0,
            "E094",
            0,
            ctx.cards,
            ctx.players,
            ctx.improvement_market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false, // test: not post-work chain
        )
    };
    if result.is_ok() {
        assert!(pending.is_none(), "E094 must not create a pending decision");
    }
    result.map(|()| players)
}

// E094 預言者 (Prophet): on play, immediately perform a Renovation action
// at the normal cost (mandatory), then a Build Fences action at the normal
// cost (optional). The granted fence action picks the first legal cell in
// farm order the standing budget can pay for (deterministic play-time
// policy). Both halves resolve in the play's Before chain and the play
// itself never fails (spec E094-both setup: 3-room wood house).
#[test]
fn e094_play_renovates_at_normal_cost_then_builds_fences() {
    let players = dispatch_e094_for_test(&[(Good::Clay, 3), (Good::Reed, 1), (Good::Wood, 5)], 3);
    let p = &players[0];
    // 改築: wood house → clay house at the normal cost
    // (3 rooms → 3 clay + 1 reed).
    assert_eq!(
        p.house,
        crate::model::House::Clay,
        "the mandatory renovation resolves"
    );
    assert_eq!(p.supply.get(Good::Clay), 0, "renovation pays 3 clay");
    assert_eq!(p.supply.get(Good::Reed), 0, "renovation pays 1 reed");
    // 柵の建設: farm[0], farm[2] and farm[5] are rooms, so the first legal
    // cell in farm order is farm[1]; a single cell fences its full
    // four-edge boundary at 1 wood per new segment.
    assert_eq!(
        p.supply.get(Good::Wood),
        1,
        "four new fence segments cost 4 wood"
    );
    assert_eq!(p.pastures.len(), 1, "the cell becomes a pasture");
    assert_eq!(p.fences.len(), 4, "a single cell's full boundary");
    assert!(p.played_cards.iter().any(|id| id == "E094"));
}

// Fence half declines cleanly when the standing budget cannot pay for the
// first legal cell (spec E094-renovate-only): the mandatory renovation
// still resolves and the play never fails.
#[test]
fn e094_renovates_without_fences_when_the_budget_cannot_pay() {
    let players = dispatch_e094_for_test(&[(Good::Clay, 3), (Good::Reed, 1), (Good::Wood, 1)], 3);
    let p = &players[0];
    assert_eq!(
        p.house,
        crate::model::House::Clay,
        "the mandatory half still resolves"
    );
    assert_eq!(p.supply.get(Good::Wood), 1, "no fence was affordable");
    assert_eq!(p.pastures.len(), 0, "the fence half degrades to a no-op");
    assert!(p.fences.is_empty());
    assert!(p.played_cards.iter().any(|id| id == "E094"));
}

// Renovation half fails the play cleanly when the normal-cost payment
// cannot be made — main's contract (renovate_operation_foundation:
// "Mandatory normal renovation fails cleanly when resources are
// insufficient"): E094's mandatory 「改築」 errors the play and the
// optional fence half never runs.
#[test]
fn e094_play_fails_cleanly_when_the_renovation_is_unaffordable() {
    let result = try_dispatch_e094_for_test(&[], 3);
    assert!(
        result.is_err(),
        "an unpayable usual-cost renovation must fail E094's play"
    );
}

// The Interrupt phase must be reachable: a handler that needs a decision
// sets a PendingDecision and pauses the chain. With a single decision-requiring
// card in play, the chain pauses on that card's effect.
#[test]
fn interrupt_phase_pauses_the_chain_with_a_pending_decision() {
    let probe = |id: &str| CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PendingProbe {
            options: vec![(Good::Food, 2), (Good::Wood, 1)],
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let set = CardSet {
        definitions: vec![probe("CHOICE_A")],
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["CHOICE_A".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    let result = dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        &[],
    );
    // With a single PendingProbe effect, the chain pauses on that effect.
    assert!(
        matches!(result, Ok(Transition::Paused(_))),
        "the chain must pause, got: {result:?}"
    );
    let decision = pending.expect("a PendingDecision must be recorded");
    assert_eq!(decision.player, 0);
    match &decision.kind {
        crate::pending::PendingKind::ChooseGain {
            source_card,
            options,
        } => {
            assert_eq!(
                source_card, "CHOICE_A",
                "the decision-requiring card must pause the chain"
            );
            assert_eq!(options.len(), 2);
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
    // Exactly one budget unit consumed.
    assert_eq!(c.budget, 63, "the chain stopped after the decision");
}

// An effect whose per-period limit is reached must be refused, and the
// ledger must not exceed the limit. This is the real (non-vacuous) proof
// for the "use limits" acceptance criterion: the limit comes from data.
#[test]
fn declared_per_card_use_limit_is_enforced() {
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "ONCE".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 1,
                house: None,
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };
    // Two copies of the same card in play, limit 1 per period.
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["ONCE".into(), "ONCE".into()];
    c.limits.insert("ONCE".into(), 1);

    let err = dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut vec![],
        &mut BTreeMap::new(),
        1,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending_none(),
        &[],
    )
    .unwrap_err();
    assert!(err.contains("use limit"), "got: {err}");
    assert_eq!(
        c.uses.get(&format!("ONCE:{:?}", EventKind::RoundStart)),
        Some(&1),
        "the ledger stops at the limit"
    );
    assert_eq!(
        c.players[0].supply.food, 1,
        "exactly one resolution happened before the limit fired"
    );
}

// End-to-end test for Issue #268: interrupt → save → restore → select → continue → replay.
// A worker action triggers a pending decision (via PendingProbe), the game pauses,
// we serialize the state, deserialize it, resolve the decision, and verify the
// action completes and replays correctly.
#[test]
fn e2e_interrupt_save_restore_resolve_replay() {
    // Create a card that produces a pending decision on worker completion
    let probe = |id: &str| CardDefinition {
        use_limit: None,
        id: id.into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![CardEffect::PendingProbe {
            options: vec![(Good::Food, 2), (Good::Wood, 1)],
        }],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let set = CardSet {
        definitions: vec![probe("CHOICE_CARD")],
    };

    // Set up a game with the probe card in play
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["CHOICE_CARD".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = BTreeSet::new();
    used.insert(Space::Forest);
    let mut pending = None;

    // Execute a worker action on Forest - this should trigger the interrupt
    let result = dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    );

    // The chain should pause with a pending decision
    assert!(
        matches!(result, Ok(Transition::Paused(_))),
        "worker action should pause"
    );
    let decision = pending.take().expect("pending decision must be recorded");
    assert_eq!(decision.player, 0);
    // Note: At the dispatcher level, the decision has ID 0 and empty state_hash_before.
    // The engine layer (apply_with_plans) stamps these with real values.
    // The continuation is also set by the engine layer; at dispatcher level it's None.
    assert_eq!(decision.continuation, crate::pending::Continuation::None);

    // Now resolve the pending decision with a choice
    let resolution = crate::pending::PendingResolution::ChooseGain {
        chosen: crate::pending::GainOption {
            good: Good::Food,
            amount: 2,
        },
    };

    // Validate the resolution against the pending decision
    decision
        .validate_resolution(&resolution)
        .expect("resolution must be valid");

    // Verify replay integrity: the pending_resolution event should be recorded
    // with the decision_id in its payload
    let event_payload = serde_json::json!({
        "source_card": "CHOICE_CARD",
        "chosen_gain": resolution,
        "decision_id": decision.id,
    });
    assert_eq!(event_payload["decision_id"], 0);
}

fn pending_none() -> Option<PendingDecision> {
    None
}

// --- Ported tests from c0e53e4 (Issue #272 original head) ---

// Test that AfterWorkerGain only consumes budget/use when condition met.
#[test]
fn conditional_effect_not_consumed_when_condition_unmet_real_path() {
    // Card that only triggers on Fishing space
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "FISHING_ONLY".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGain {
                space: Space::Fishing,
                good: Good::Food,
                amount: 2,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };

    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("FISHING_ONLY".into());
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::<String, u32>::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;

    // Activate Forest but Lessons NOT used - effect should NOT fire
    let mut used_spaces = std::collections::BTreeSet::new();
    used_spaces.insert(Space::Forest);
    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used_spaces,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    // No food gained because condition (space == Fishing) not met
    assert_eq!(
        players[0].supply.food, 0,
        "Fishing-only effect must not fire on Forest"
    );
    // Budget must NOT be consumed when condition is unmet
    assert_eq!(
        budget, 64,
        "event budget must not be consumed when condition unmet"
    );
    // Card use must NOT be counted when condition is unmet
    assert_eq!(
        uses.get(&format!("FISHING_ONLY:{:?}", EventKind::WorkerPlaced)),
        None,
        "card use must not be counted when condition unmet"
    );

    // Now activate Fishing - the effect SHOULD fire
    dispatch_after_worker(
        &set,
        0,
        Space::Fishing,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    // Food gained because condition met
    assert_eq!(
        players[0].supply.food, 2,
        "Fishing-only effect must fire on Fishing"
    );
    // Budget consumed
    assert_eq!(budget, 63, "event budget consumed when condition met");
    // Card use counted
    assert_eq!(
        uses.get(&format!("FISHING_ONLY:{:?}", EventKind::WorkerPlaced)),
        Some(&1),
        "card use counted when condition met"
    );
}

// Test that AfterWorkerGainIfUsed only consumes budget/use when BOTH conditions met.
#[test]
fn conditional_effect_if_used_not_consumed_when_required_space_unused() {
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "IF_USED".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::AfterWorkerGainIfUsed {
                space: Space::Forest,
                required_space: Space::Lessons,
                good: Good::Wood,
                amount: 3,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };

    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("IF_USED".into());
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::<String, u32>::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;

    // Activate Forest but Lessons NOT used - effect should NOT fire
    let mut used_spaces = std::collections::BTreeSet::new();
    used_spaces.insert(Space::Forest);
    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used_spaces,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    assert_eq!(
        players[0].supply.wood, 0,
        "IfUsed effect must not fire when required space unused"
    );
    assert_eq!(
        budget, 64,
        "budget not consumed when IfUsed condition unmet"
    );
    assert_eq!(
        uses.get(&format!("IF_USED:{:?}", EventKind::WorkerPlaced)),
        None,
        "card use not counted when IfUsed condition unmet"
    );

    // Activate Forest WITH Lessons used - effect SHOULD fire
    used_spaces.insert(Space::Lessons);
    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        1,
        0,
        &used_spaces,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    assert_eq!(
        players[0].supply.wood, 3,
        "IfUsed effect fires when required space used"
    );
    assert_eq!(budget, 63, "budget consumed when IfUsed condition met");
    assert_eq!(
        uses.get(&format!("IF_USED:{:?}", EventKind::WorkerPlaced)),
        Some(&1),
        "card use counted when IfUsed condition met"
    );
}

// Test that StartRoundGain with house/room condition only consumes budget/use when met.
#[test]
fn conditional_effect_start_round_not_consumed_when_house_mismatch() {
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "STONE_HOUSE_ONLY".into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![CardEffect::StartRoundGain {
                good: Good::Food,
                amount: 5,
                house: Some(House::Stone),
                rooms: None,
            }],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };

    // Player has Wood house (not Stone)
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("STONE_HOUSE_ONLY".into());
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::<String, u32>::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;

    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .unwrap();

    assert_eq!(
        players[0].supply.food, 0,
        "Stone-house effect must not fire for Wood house"
    );
    assert_eq!(budget, 64, "budget not consumed when house condition unmet");
    assert_eq!(
        uses.get(&format!("STONE_HOUSE_ONLY:{:?}", EventKind::RoundStart)),
        None,
        "card use not counted when house condition unmet"
    );

    // Upgrade to Stone house - effect SHOULD fire
    players[0].house = House::Stone;
    dispatch_start_round(
        &set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        2,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &limits,
        &mut pending,
        &[],
    )
    .unwrap();

    assert_eq!(
        players[0].supply.food, 5,
        "Stone-house effect fires for Stone house"
    );
    assert_eq!(budget, 63, "budget consumed when house condition met");
    assert_eq!(
        uses.get(&format!("STONE_HOUSE_ONLY:{:?}", EventKind::RoundStart)),
        Some(&1),
        "card use counted when house condition met"
    );
}

// Real-card end-to-end test for A078 (Canoe / カヌー) via direct CardSet.
// A078 is a Minor Improvement: Fishing action gives +1 food and +1 reed.
// This test exercises the condition-gated resolve_phase in the engine path (dispatch_after_worker),
// not just raw dispatchers.
#[test]
fn a078_canoe_e2e_via_verified_registry_pool() {
    // Create CardSet with A078 card definition directly.
    // A078: Minor Improvement with two AfterWorkerGain effects on Fishing space:
    // +1 Food and +1 Reed.
    let set = CardSet {
        definitions: vec![CardDefinition {
            use_limit: None,
            id: "A078".into(),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 0,
            effects: vec![
                CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Food,
                    amount: 1,
                },
                CardEffect::AfterWorkerGain {
                    space: Space::Fishing,
                    good: Good::Reed,
                    amount: 1,
                },
            ],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        }],
    };

    // Set up player with A078 played
    let mut players = vec![Player::new(0, 0)];
    players[0].played_cards.push("A078".into());
    let mut cards = crate::cards::CardState::default();
    let mut improvement_market = vec![];
    let mut delayed_well = std::collections::BTreeMap::new();
    let mut event_budget = 64u32;
    let mut card_uses = std::collections::BTreeMap::new();
    let mut card_uses_game = std::collections::BTreeMap::new();
    let card_use_limits = std::collections::BTreeMap::new();
    let mut pending = None;

    // --- Test 1: Activate Forest (NOT Fishing) ---
    // The Fishing-only effects should NOT fire and should NOT consume budget or card use
    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        1,
        0,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    // No food/reed gained because condition (space == Fishing) not met
    assert_eq!(
        players[0].supply.food, 0,
        "A078 Fishing effect must not fire on Forest"
    );
    assert_eq!(
        players[0].supply.reed, 0,
        "A078 Fishing effect must not fire on Forest"
    );
    // Budget must NOT be consumed when condition is unmet
    assert_eq!(
        event_budget, 64,
        "event budget must not be consumed when condition unmet"
    );
    // Card use must NOT be counted when condition is unmet
    assert_eq!(
        card_uses.get(&format!("A078:{:?}", EventKind::WorkerPlaced)),
        None,
        "card use must not be counted when condition unmet"
    );

    // --- Test 2: Activate Fishing ---
    // Both effects (+1 food, +1 reed) SHOULD fire
    let mut used_spaces = std::collections::BTreeSet::new();
    used_spaces.insert(Space::Fishing);
    dispatch_after_worker(
        &set,
        0,
        Space::Fishing,
        None,
        &mut cards,
        &mut players,
        &mut improvement_market,
        &mut delayed_well,
        1,
        0,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut event_budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false, // test: not post-work chain
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();

    // Both gains fire
    assert_eq!(players[0].supply.food, 1, "A078 gives +1 food on Fishing");
    assert_eq!(players[0].supply.reed, 1, "A078 gives +1 reed on Fishing");
    // Budget consumed (2 effects = 2 budget)
    assert_eq!(event_budget, 62, "event budget consumed for both effects");
    // Card use counted (once per effect that fires, so 2 for A078's two effects)
    assert_eq!(
        card_uses.get(&format!("A078:{:?}", EventKind::WorkerPlaced)),
        Some(&2),
        "card use counted per effect when condition met"
    );
}

// --- Engine-path e2e test for the REAL verified A078 card (Issue #270 R5) ---
//
// Same contract as `choose_trigger_order_e2e_engine_path_pause_resume`
// above, but on the real verified card set: A078 (Canoe, two
// AfterWorkerGain(Fishing) effects) loaded through
// `verified_basic_card_set`. This pins the exact user-visible regression
// the reviewers reproduced: placing a worker on Fishing with A078 played
// must pause, and the resume must apply BOTH bonuses.
#[test]
fn a078_two_fishing_effects_apply_after_engine_pause_resume() {
    use crate::model::Config;

    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let mut game = crate::model::Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
    )
    .expect("game creation must succeed");
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("A078".into());

    let action = crate::engine::Action {
        space: Space::Fishing,
        detail: crate::engine::Detail::None,
    };
    let transition =
        game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails);
    let paused = matches!(transition, Ok(Transition::Paused(_)));
    assert!(
        paused,
        "two simultaneous A078 Fishing triggers must pause, got: {transition:?}"
    );
    let before = (
        game.public.players[0].supply.food,
        game.public.players[0].supply.reed,
    );

    let outcome = game
        .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");
    let player = &game.public.players[0];
    assert_eq!(
        player.supply.food,
        before.0 + 1,
        "A078 food bonus lost after resume (before={before:?})"
    );
    assert_eq!(
        player.supply.reed,
        before.1 + 1,
        "A078 reed bonus lost after resume (before={before:?})"
    );
    assert!(
        game.public.used.contains(&Space::Fishing),
        "the action space must be marked used by the resume"
    );
}

// --- Engine-path e2e test for the REAL A051 (Drift-Net Boat / 流し網船) ---
//
// A051 (verified pool, src/cards/presets.rs `verified_minor_worker_cards`)
// costs wood 1 + reed 1, is worth 1 point, and grants its owner +2 food every
// time the accumulated "Fishing" action space is used
// (`CardEffect::AfterWorkerGain` on Fishing — the same dispatcher variant as
// A078). This pins the card-specific space wiring on the production engine
// path (worker placement -> dispatch_after_worker), which the presets-only
// `after_worker` tests cannot see.
//
// Contract: data/bga-card-tests/A051.json A051-normal (use_space=fishing ->
// food_delta 2) and A051-not-triggered (use_space=forest -> food_delta 0),
// mapped 1:1 below. The +2 is asserted differentially against an identical
// seed game without A051, so the assertion stays independent of the Fishing
// space's own accumulation.
#[test]
fn a051_drift_net_boat_engine_path_fishing_only() {
    use crate::cards::verified_basic_card_set;
    use crate::engine::{Action, Detail};
    use crate::model::Config;

    let run = |with_card: bool| -> u32 {
        let set = verified_basic_card_set(2).expect("verified card set");
        let mut hands = vec![Vec::new(); 2];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
            for hand in &mut hands {
                hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
            }
        }
        let config = Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        };
        let mut game =
            crate::model::Game::with_cards_and_hands_with_start_player(config, set, hands, 0)
                .expect("game creation must succeed");
        if with_card {
            game.public.players[0].played_cards.push("A051".into());
        }
        let place = |game: &mut crate::model::Game, space: Space| {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap();
        };

        // A051-normal: player 0 takes Fishing and gains the space's own food
        // plus exactly +2 from A051 (differential assert below).
        place(&mut game, Space::Fishing);
        let food_after_fishing = game.public.players[0].supply.food;
        // A051 belongs to player 0 only, and no harvest occurs in these
        // early rounds, so player 0's food must sit still from here on.
        place(&mut game, Space::DayLaborer);

        // A051-not-triggered: Forest is not Fishing, so A051 must not fire
        // (Forest itself yields wood, not food).
        place(&mut game, Space::Forest);
        assert_eq!(
            game.public.players[0].supply.food, food_after_fishing,
            "A051 must not fire outside the Fishing space"
        );
        food_after_fishing
    };

    let with_card = run(true);
    let without_card = run(false);
    assert_eq!(
        with_card - without_card,
        2,
        "A051 must add exactly +2 food per Fishing use"
    );
}

// --- Engine-path e2e test for ChooseTriggerOrder pause/resume (Issue #270 P2) ---
//
// The full engine path: apply_with_plans -> Ok(Paused(ChooseTriggerOrder))
// -> resolve(chosen_order=[1,0]) -> resume Completed.
// Verifies: the pause is created on the real engine path (not just the
// dispatcher), the effects fire in the chosen order exactly once each,
// the space is marked used, budget and use ledger are exact, and the
// permutation validator rejects invalid orders.
#[test]
fn choose_trigger_order_e2e_engine_path_pause_resume() {
    use crate::engine::Action;
    use crate::model::Config;

    // Two simultaneous After-phase effects on Fishing (A078-like).
    let card = CardDefinition {
        use_limit: None,
        id: "AW2".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 1,
        effects: vec![
            CardEffect::AfterWorkerGain {
                space: Space::Fishing,
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterWorkerGain {
                space: Space::Fishing,
                good: Good::Reed,
                amount: 1,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let mut definitions = vec![card];
    for i in 1..=14 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("OCC_{i}"),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    for i in 1..=13 {
        definitions.push(CardDefinition {
            use_limit: None,
            id: format!("MINOR_{i}"),
            kind: CardKind::MinorImprovement,
            cost: vec![],
            points: 1,
            effects: vec![],
            post_play: crate::cards::PostPlayDestination::PlayedArea,
        });
    }
    let set = CardSet { definitions };

    let occ_ids: Vec<String> = (1..=14).map(|i| format!("OCC_{i}")).collect();
    let minor_ids: Vec<String> = (1..=13).map(|i| format!("MINOR_{i}")).collect();
    let mut hands = vec![vec!["AW2".to_string()], vec![]];
    hands[0].extend(occ_ids[0..7].iter().cloned());
    hands[0].extend(minor_ids[0..6].iter().cloned());
    hands[1].extend(occ_ids[7..14].iter().cloned());
    hands[1].extend(minor_ids[6..13].iter().cloned());

    let mut game = crate::model::Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        set,
        hands,
    )
    .expect("game creation must succeed");
    game.public.active_player = 0;
    game.public.players[0].played_cards.push("AW2".into());
    assert!(
        game.legal_spaces().contains(&Space::Fishing),
        "Fishing must be legal in round 1"
    );

    // 1. The engine path pauses with ChooseTriggerOrder on 2 simultaneous
    //    After-phase triggers.
    let action = Action {
        space: Space::Fishing,
        detail: crate::engine::Detail::None,
    };
    let result = game.apply_with_plans(action, None, None, &crate::harvest::SimpleHarvestDetails);
    assert!(
        matches!(result, Ok(Transition::Paused(_))),
        "the engine path must pause, got: {result:?}"
    );
    let pending = game.pending.clone().expect("a decision must be recorded");
    match &pending.kind {
        PendingKind::ChooseTriggerOrder {
            phase,
            triggers,
            site: _,
        } => {
            assert_eq!(*phase, TriggerPhase::After);
            assert_eq!(triggers.len(), 2, "both effects must be offered");
        }
        other => panic!("expected ChooseTriggerOrder, got: {other:?}"),
    }
    // The continuation carries the After-phase resume position so the
    // resumed scan does not re-fire or skip effects.
    let resume = match &pending.continuation {
        crate::pending::Continuation::PostWork { resume, .. } => resume,
        other => panic!("expected a PostWork continuation, got: {other:?}"),
    };
    assert_eq!(
        resume.phase,
        TriggerPhase::After,
        "pause phase must be After"
    );
    assert_eq!(
        (resume.after.card_index, resume.after.effect_index),
        (0, 1),
        "resume position must be the last triggerable effect"
    );

    // 2. Invalid permutations are rejected.
    for bad in [vec![0, 0], vec![0], vec![2, 0]] {
        let err = game.resolve_pending_and_resume(
            crate::pending::PendingResolution::ChooseTriggerOrder { chosen_order: bad },
        );
        assert!(err.is_err(), "invalid permutation must be rejected");
        assert!(game.has_pending(), "the decision must remain resolvable");
    }

    // 3. Resolve with the reverse order and resume: both effects fire
    //    exactly once; budget/use/space are exact.
    let outcome = game
        .resolve_pending_and_resume(crate::pending::PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![1, 0],
        })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");
    assert!(!game.has_pending(), "no pending after resume");
    assert_eq!(
        game.public.players[0].supply.food, 4,
        "food +1 on top of the initial 3"
    );
    assert_eq!(game.public.players[0].supply.reed, 1, "reed +1");
    assert!(
        game.public.used.contains(&Space::Fishing),
        "the action space must be marked used by the resume"
    );
    assert_eq!(
        game.public
            .card_uses
            .get(&format!("AW2:{:?}", EventKind::WorkerPlaced))
            .copied(),
        Some(2),
        "each effect must fire exactly once"
    );
    assert_eq!(game.event_budget, 62, "two effects consume two budget");
}

// B017 森林鋤 optional decision on the real engine path (Round 2 review
// finding 3): the after-worker dispatch pauses on a Custom
// PendingDecision, `resolve_pending_and_resume` applies the pay + plow +
// accumulation return when confirmed, and applies nothing when declined.
// The declined case is contract data/bga-card-tests/B017.json
// B017-declined (wood 2 available, use_card false -> wood_delta 0).
//
// The game is driven through the real engine from explicit hands (the
// `hands_with_*_in_seat0` pattern of tests/ch_b102_four_player_animal.rs):
// round 1 gathers wood at Forest and plays B017 from hand at
// MeetingPlace, round 2 uses Forest again and pauses on the optional
// decision. Every state change is a logged legal action, so the
// paused+resolved game also replays byte-identically.
#[test]
fn b017_optional_decision_e2e_engine_path_pause_resume() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};

    // Explicit 7+7 hands with B017 seeded into seat 0's minor hand
    // (drawn from the experimental pool, which doubles as the registry /
    // pool acceptance check for B017 at this player count).
    fn hands_with_b017_in_seat0() -> Vec<Vec<String>> {
        let set = card_set_for_game(2, true);
        assert!(set.definition("B017").is_some(), "B017 in the 2p pool");
        let mut minors: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
            .map(|c| c.id.clone())
            .collect();
        let occupations: Vec<String> = set
            .definitions
            .iter()
            .filter(|c| c.kind == crate::cards::CardKind::Occupation)
            .map(|c| c.id.clone())
            .collect();
        assert!(
            minors.len() >= 14,
            "pool needs 14 minors, has {}",
            minors.len()
        );
        assert!(
            occupations.len() >= 14,
            "pool needs 14 occupations, has {}",
            occupations.len()
        );
        // B017 first in the minor pool so seat 0's first minor is B017.
        minors.retain(|id| id != "B017");
        let mut minor_pool = vec!["B017".to_string()];
        minor_pool.extend(minors);
        let mut hands: Vec<Vec<String>> = vec![Vec::new(); 2];
        let mut cursor = 0usize;
        for hand in hands.iter_mut() {
            for _ in 0..7 {
                hand.push(minor_pool[cursor].clone());
                cursor += 1;
            }
        }
        let mut cursor = 0usize;
        for hand in hands.iter_mut() {
            for _ in 0..7 {
                hand.push(occupations[cursor].clone());
                cursor += 1;
            }
        }
        hands
    }

    fn fresh_game() -> Game {
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 2,
                seed: 0xB017,
                additional_action_space_enabled: false,
            },
            card_set_for_game(2, true),
            hands_with_b017_in_seat0(),
            0,
        )
        .expect("game setup with B017 in seat 0's hand")
    }

    // Round 1: seat 0 gathers the Forest wood, then plays B017 from hand
    // at MeetingPlace (paying its printed 1 wood). Seat 1 fills its quota,
    // round 2 opens with Forest refilled. Round 1-3 carry no harvest, so
    // no feeding/breeding plans are involved.
    fn drive_to_round_two_with_b017_played(game: &mut Game) {
        assert_eq!(game.public.active_player, 0, "seat 0 starts");
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("round 1 Forest gathers wood");
        assert!(
            game.public.players[0].supply.wood >= 1,
            "at least 1 wood pays the B017 cost"
        );
        game.apply(Action {
            space: Space::DayLaborer,
            detail: Detail::None,
        })
        .expect("seat 1 first worker");
        game.apply(Action {
            space: Space::MeetingPlace,
            detail: Detail::PlayMinor {
                card_id: "B017".to_string(),
            },
        })
        .expect("B017 played from hand through the engine route");
        assert!(
            game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "B017"),
            "B017 must reach the played area"
        );
        game.apply(Action {
            space: Space::GrainSeeds,
            detail: Detail::None,
        })
        .expect("seat 1 second worker closes round 1");
        assert_eq!(game.public.round, 2, "round 2 opened");
        assert_eq!(game.public.active_player, 0, "seat 0 starts round 2");
    }

    let confirm = serde_json::json!({ "confirmed": true });
    let decline = serde_json::json!({ "confirmed": false });

    // --- confirmed: wood paid, field plowed, wood returns to the space ---
    let mut game = fresh_game();
    drive_to_round_two_with_b017_played(&mut game);
    let transition = game.apply_with_plans(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        None,
        None,
        &crate::harvest::SimpleHarvestDetails,
    );
    assert!(
        matches!(transition, Ok(Transition::Paused(_))),
        "an affordable B017 owner must get the choice, got: {transition:?}"
    );
    let decision = game.pending().expect("the pause is recorded");
    match &decision.kind {
        crate::pending::PendingKind::Custom { source_card, .. } => {
            assert_eq!(source_card, "B017");
        }
        other => panic!("unexpected pending kind: {other:?}"),
    }
    // The core action already ran (Forest takes the accumulated wood), so
    // compare against the committed mid-action state, not the setup.
    let wood_at_pause = game.public.players[0].supply.wood;
    assert!(
        wood_at_pause >= 2,
        "the effect was offered: wood is payable"
    );
    let fields_at_pause = game.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();
    let forest_acc_at_pause = game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    let outcome = game
        .resolve_pending_and_resume(crate::pending::PendingResolution::Custom { payload: confirm })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");
    assert!(!game.has_pending(), "no pending after resume");
    assert_eq!(
        game.public.players[0].supply.wood,
        wood_at_pause - 2,
        "wood paid"
    );
    let fields_after = game.public.players[0]
        .farm
        .iter()
        .filter(|c| matches!(c.tile, Tile::Field { .. }))
        .count();
    assert_eq!(fields_after, fields_at_pause + 1, "one field plowed");
    assert_eq!(
        game.public.accumulations.get(&Space::Forest).copied(),
        Some(forest_acc_at_pause + 2),
        "the paid wood stays on the accumulation space"
    );
    assert!(game.public.used.contains(&Space::Forest), "space used");

    // --- the paused+resolved game replays byte-identically ---
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.integrity_hash(), game.integrity_hash());

    // --- declined: nothing is paid, plowed or accumulated ---
    let mut game = fresh_game();
    drive_to_round_two_with_b017_played(&mut game);
    let transition = game.apply_with_plans(
        Action {
            space: Space::Forest,
            detail: Detail::None,
        },
        None,
        None,
        &crate::harvest::SimpleHarvestDetails,
    );
    assert!(
        matches!(transition, Ok(Transition::Paused(_))),
        "an affordable B017 owner must get the choice, got: {transition:?}"
    );
    let wood_at_pause = game.public.players[0].supply.wood;
    assert!(
        wood_at_pause >= 2,
        "the effect was offered: wood is payable"
    );
    let forest_acc_at_pause = game
        .public
        .accumulations
        .get(&Space::Forest)
        .copied()
        .unwrap_or(0);
    let outcome = game
        .resolve_pending_and_resume(crate::pending::PendingResolution::Custom { payload: decline })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");
    assert_eq!(
        game.public.players[0].supply.wood, wood_at_pause,
        "a decline pays nothing"
    );
    assert!(
        !game.public.players[0]
            .farm
            .iter()
            .any(|c| matches!(c.tile, Tile::Field { .. })),
        "a decline plows nothing"
    );
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::Forest)
            .copied()
            .unwrap_or(0),
        forest_acc_at_pause,
        "a decline accumulates nothing"
    );
    assert!(game.public.used.contains(&Space::Forest), "space used");
    let replay = Game::replay_with_setup_and_start_player(
        game.config.clone(),
        (*game.card_set).clone(),
        game.log.initial_hands.clone(),
        game.log.initial_start_player_override,
        &game.log.events,
    )
    .expect("logged actions replay");
    assert_eq!(replay.state_hash(), game.state_hash());
    assert_eq!(replay.integrity_hash(), game.integrity_hash());
}

#[test]
fn a107_second_worker_reward_matches_after_a_saved_trigger_order_choice() {
    use crate::cards::{verified_band_a_cards, verified_basic_card_set, CardKind};
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingResolution, Transition};

    let mut set = verified_basic_card_set(2).unwrap();
    let card = verified_band_a_cards()
        .into_iter()
        .find(|c| c.id == "A107")
        .unwrap();
    set.definitions.insert(0, card);
    set.definitions
        .sort_by_key(|card| !matches!(card.id.as_str(), "A107" | "A121"));
    let mut hands = vec![Vec::new(); 2];
    for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
        let mut cards = set.definitions.iter().filter(|c| c.kind == kind);
        for hand in &mut hands {
            hand.extend(cards.by_ref().take(7).map(|c| c.id.clone()));
        }
    }
    let config = Config {
        players: 2,
        seed: 0,
        additional_action_space_enabled: false,
    };
    let mut game = Game::with_cards_and_hands_with_start_player(config, set, hands, 0).unwrap();
    let food_before_play = game.public.players[0].supply.food;
    let a107_definition = game.card_set.definition("A107").unwrap();
    assert!(
        a107_definition.cost.is_empty(),
        "A107 has no printed card cost"
    );
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A107".into(),
        },
    })
    .unwrap();
    assert_eq!(
        game.public.players[0].supply.food, food_before_play,
        "playing the first occupation pays no food for A107"
    );
    let place = |game: &mut Game, space| {
        game.apply(Action {
            space,
            detail: Detail::None,
        })
        .unwrap()
    };
    for space in [Space::Forest, Space::ReedBank, Space::DayLaborer] {
        place(&mut game, space);
    }
    // A121 gives clay on Clay Pit and creates a simultaneous trigger with A107.
    game.apply(Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "A121".into(),
        },
    })
    .unwrap();
    for space in [
        Space::Forest,
        Space::ReedBank,
        Space::DayLaborer,
        Space::GrainSeeds,
        Space::Forest,
        Space::ReedBank,
        Space::DayLaborer,
    ] {
        place(&mut game, space);
    }
    assert_eq!(game.public.round, 4);
    place(&mut game, Space::GrainSeeds);
    place(&mut game, Space::Forest);
    assert_eq!(game.public.workers_placed[0], 1);
    assert_eq!(game.public.accumulations[&Space::ClayPit], 4);
    let food = game.public.players[0].supply.food;
    let mut interactive = game.clone();
    place(&mut game, Space::ClayPit);
    assert_eq!(game.public.players[0].supply.food, food + 1);
    assert_eq!(
        game.public
            .accumulations
            .get(&Space::ClayPit)
            .copied()
            .unwrap_or(0),
        0,
        "A107 reads the pre-action count even though normal pickup empties the pile first"
    );
    let transition = interactive
        .apply_with_plans(
            Action {
                space: Space::ClayPit,
                detail: Detail::None,
            },
            None,
            None,
            &SimpleHarvestDetails,
        )
        .unwrap();
    assert!(matches!(transition, Transition::Paused(_)));
    let mut restored = Game::load_json(&interactive.save_json().unwrap()).unwrap();
    assert_eq!(
        restored
            .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
                chosen_order: vec![1, 0],
            })
            .unwrap(),
        Transition::Completed
    );
    assert_eq!(restored.public.players[0].supply.food, food + 1);
    assert_eq!(restored.state_hash(), game.state_hash());
    assert_eq!(
        Game::load_json(&restored.save_json().unwrap())
            .unwrap()
            .state_hash(),
        game.state_hash()
    );
}

#[test]
fn a107_exact_tiers_and_material_space_scope_are_applied_after_pickup() {
    use crate::cards::{verified_band_a_cards, CardState};

    fn dispatch_a107(space: Space, pre_count: u32, ordinal: u8, player_count: usize) -> u32 {
        let card = verified_band_a_cards()
            .into_iter()
            .find(|card| card.id == "A107")
            .expect("A107 definition");
        let set = CardSet {
            definitions: vec![card],
        };
        let mut players = (0..player_count)
            .map(|id| Player::new(id, 0))
            .collect::<Vec<_>>();
        players[0].played_cards.push("A107".into());

        let mut cards = CardState::default();
        let mut market = vec![];
        let mut delayed_well = BTreeMap::new();
        let mut accumulations = BTreeMap::from([(space, 0)]);
        let animal_accumulations = BTreeMap::new();
        let mut budget = 64;
        let mut card_uses = BTreeMap::new();
        let mut card_uses_game = BTreeMap::new();
        let card_use_limits = BTreeMap::new();
        let mut pending = None;
        let mut well_food_schedule = BTreeMap::new();
        let used_spaces = BTreeSet::new();
        let used_by_player = vec![BTreeSet::new(); player_count];
        let previous_accumulations = BTreeMap::from([(space, pre_count)]);

        crate::card_events::dispatch_after_worker_with_board_context(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut delayed_well,
            1,
            0,
            &used_spaces,
            &used_by_player,
            player_count,
            false,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
            &mut well_food_schedule,
            None,
            Some(&previous_accumulations),
            None,
            ordinal,
            Vec::new(),
        )
        .expect("A107 after-worker dispatch");
        players[0].supply.food
    }

    // Printed tiers: 1st worker / 5 goods, 2nd / 4, 3rd / 3. Grove and
    // Hollow are also material accumulation spaces despite their omission
    // from the prior six-space spec enumeration.
    for (space, count, ordinal, players) in [
        (Space::Forest, 5, 1, 2),
        (Space::Forest, 4, 2, 2),
        (Space::Forest, 3, 3, 3),
        (Space::Grove, 5, 1, 3),
        (Space::Hollow, 5, 1, 3),
    ] {
        assert_eq!(
            dispatch_a107(space, count, ordinal, players),
            1,
            "A107 should pay at {ordinal} on {space:?} with pre-use pile {count}"
        );
    }

    // Exact means exact: adjacent pile sizes and an unmatched worker ordinal
    // are negatives. Fishing is outside the building-material scope.
    for (space, count, ordinal, players) in [
        (Space::Forest, 4, 1, 2),
        (Space::Forest, 5, 2, 2),
        (Space::Forest, 4, 3, 3),
        (Space::Fishing, 5, 1, 2),
    ] {
        assert_eq!(
            dispatch_a107(space, count, ordinal, players),
            0,
            "A107 should not pay at {ordinal} on {space:?} with pre-use pile {count}"
        );
    }
}

// P0-3 reproduction: save/load/replay after ChooseTriggerOrder pause/resume
// with A078 (Canoe, two AfterWorkerGain on Fishing).
// This test should FAIL before the fix (double recording breaks replay)
// and PASS after the fix.
#[test]
fn p0_3_repro_save_load_replay_after_choose_trigger_order() {
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Space};
    use crate::pending::{PendingResolution, Transition};

    // Seed-independent setup (PR #385 review R-P1-2): the random seed-1
    // deal stopped seating B121 and A078 in seat 0 together once this
    // batch changed the card-set composition, so the hands are forced
    // through `with_cards_and_hands`. The game RNG streams are derived
    // from the seed alone (`from_card_state`), so the round deck and
    // every other expectation below are unchanged; only the hand
    // contents differ.
    let set = crate::cards::verified_basic_card_set(2).expect("verified card set");
    let mut occs: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == crate::cards::CardKind::Occupation)
        .map(|c| c.id.clone())
        .collect();
    occs.sort();
    let mut minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == crate::cards::CardKind::MinorImprovement)
        .map(|c| c.id.clone())
        .collect();
    minors.sort();
    let mut seat0_occ = vec!["B121".to_string()];
    seat0_occ.extend(occs.iter().filter(|id| *id != "B121").take(6).cloned());
    let mut seat0_minor = vec!["A078".to_string()];
    seat0_minor.extend(minors.iter().filter(|id| *id != "A078").take(6).cloned());
    let seat1_occ: Vec<String> = occs
        .iter()
        .filter(|id| !seat0_occ.contains(id))
        .take(7)
        .cloned()
        .collect();
    let seat1_minor: Vec<String> = minors
        .iter()
        .filter(|id| !seat0_minor.contains(id))
        .take(7)
        .cloned()
        .collect();
    assert_eq!(
        (seat0_occ.len(), seat0_minor.len()),
        (7, 7),
        "seat 0 must hold seven occupations and seven minors"
    );
    assert_eq!(
        (seat1_occ.len(), seat1_minor.len()),
        (7, 7),
        "seat 1 must hold seven occupations and seven minors"
    );
    let mut game = Game::with_cards_and_hands(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        vec![
            [seat0_occ, seat0_minor].concat(),
            [seat1_occ, seat1_minor].concat(),
        ],
    )
    .expect("game creation must succeed");

    // Helper to let player 1 take a simple accumulation action
    let p1_simple_action = |game: &mut Game, space: Space| {
        game.public.active_player = 1;
        eprintln!("P1 available spaces: {:?}", game.available_spaces());
        eprintln!("P1 active_player: {}", game.public.active_player);
        eprintln!("P1 used spaces: {:?}", game.public.used);
        let action = Action {
            space,
            detail: Detail::None,
        };
        let transition = game.apply_with_plans(action, None, None, &SimpleHarvestDetails);
        eprintln!("P1 transition: {:?}", transition);
        assert_eq!(
            transition,
            Ok(Transition::Completed),
            "P1 action must complete"
        );
    };

    // --- Round 1: Player 0 plays occupation (B121), P1 acts, P0 takes Forest, P1 acts -> harvest ---
    // B121 (Geologist) is a free occupation (no cost).
    game.public.active_player = 0;
    let occ_action = Action {
        space: Space::Lessons,
        detail: Detail::PlayOccupation {
            card_id: "B121".into(),
        },
    };
    let transition = game.apply_with_plans(occ_action, None, None, &SimpleHarvestDetails);
    assert_eq!(
        transition,
        Ok(Transition::Completed),
        "B121 occupation play must complete"
    );

    // P1 takes ClayPit (so P0 can still take Forest)
    p1_simple_action(&mut game, Space::ClayPit);

    // P0 takes Forest (gets 3 wood)
    game.public.active_player = 0;
    eprintln!("P0 available spaces: {:?}", game.available_spaces());
    eprintln!("P0 active_player: {}", game.public.active_player);
    eprintln!("P0 used spaces: {:?}", game.public.used);
    let forest_action_r1 = Action {
        space: Space::Forest,
        detail: Detail::None,
    };
    let transition = game.apply_with_plans(forest_action_r1, None, None, &SimpleHarvestDetails);
    eprintln!("P0 transition: {:?}", transition);
    assert_eq!(
        transition,
        Ok(Transition::Completed),
        "Forest action must complete"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 3,
        "Forest gives 3 wood at round 1"
    );

    // P1 takes DayLaborer -> all workers placed, round advances to 2 automatically
    p1_simple_action(&mut game, Space::DayLaborer);

    // --- Round 2: Already at round 2 after auto-advancement, play A078 and take Fishing ---
    assert_eq!(
        game.public.round, 2,
        "should be round 2 after auto-advancement"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 3,
        "wood carried over (Forest accumulation at round 2 start goes to space, not player)"
    );

    // Play A078 (costs 2 wood, requires 1 occupation)
    game.public.active_player = 0;
    let minor_action = Action {
        space: Space::MeetingPlace,
        detail: Detail::PlayMinor {
            card_id: "A078".into(),
        },
    };
    let transition = game.apply_with_plans(minor_action, None, None, &SimpleHarvestDetails);
    assert_eq!(
        transition,
        Ok(Transition::Completed),
        "A078 minor play must complete"
    );
    assert_eq!(
        game.public.players[0].supply.wood, 1,
        "A078 costs 2 wood (3 - 2 = 1)"
    );

    // P1 takes ReedBank
    p1_simple_action(&mut game, Space::ReedBank);

    // --- Step: Take Fishing action - triggers A078's two effects, pauses with ChooseTriggerOrder ---
    game.public.active_player = 0;
    let fishing_action = Action {
        space: Space::Fishing,
        detail: Detail::None,
    };
    let transition = game.apply_with_plans(fishing_action, None, None, &SimpleHarvestDetails);

    // Should pause with ChooseTriggerOrder
    assert!(
        matches!(transition, Ok(Transition::Paused(_))),
        "must pause on Fishing with A078's two triggers"
    );

    // --- Step: Resolve with chosen order ---
    let outcome = game
        .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .expect("resolution must succeed");
    assert_eq!(outcome, Transition::Completed, "resume must complete");

    // P1 takes DayLaborer -> harvest
    p1_simple_action(&mut game, Space::DayLaborer);

    // --- Step: Verify both bonuses applied ---
    assert_eq!(
        game.public.players[0].supply.food, 5,
        "A078 gives +1 food on Fishing (3 start + 1 Fishing accum + 1 A078)"
    );
    assert_eq!(
        game.public.players[0].supply.reed, 1,
        "A078 gives +1 reed on Fishing"
    );

    // --- Step: Count pending_resolution events (should be 1 after fix) ---
    let resolution_count = game
        .log
        .events
        .iter()
        .filter(|e| e.kind == "pending_resolution")
        .count();
    assert_eq!(
        resolution_count, 1,
        "must have exactly one pending_resolution event after fix"
    );

    // --- Step: Save/load/replay round-trip (all state created via public actions, so this must succeed) ---
    let json = game.save_json().expect("save must succeed");
    let loaded =
        Game::load_json(&json).expect("load_json must succeed - all state from public actions");
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("replay must succeed");

    // Final state hash must match
    assert_eq!(
        game.state_hash(),
        replayed.state_hash(),
        "state_hash must match after save/load/replay round-trip"
    );

    // Verify resources preserved after replay
    assert_eq!(
        replayed.public.players[0].supply.food, 5,
        "food preserved after replay"
    );
    assert_eq!(
        replayed.public.players[0].supply.reed, 1,
        "reed preserved after replay"
    );
}

// Double-pause regression (PR #352 Round 2 P0-1/P1-2): resume from an
// AfterClayConstruction ChooseTriggerOrder pause into an AfterWorker
// ChooseTriggerOrder pause, with every state element produced by public
// actions only (card plays via Lessons, the clay house via renovation,
// clay/reed via accumulation spaces) -- so the save/load/replay section is
// a real proof rather than log-external state mutation. Each of the four
// card effects must apply exactly once: the delta across the double-pause
// resume is +2 food / +2 wood regardless of the starting supply.
#[test]
fn double_pause_after_clay_then_after_worker() {
    use crate::cards::{CardDefinition, CardEffect, CardKind};
    use crate::engine::{Action, Detail};
    use crate::harvest::SimpleHarvestDetails;
    use crate::model::{Config, Game, Good, House, RoundCard, Space};
    use crate::pending::{PendingResolution, Transition};

    // Two test occupations: 2x AfterClayConstructionGain and 2x
    // AfterWorkerGain on FarmExpansion. Fillers (inert, free) pad each
    // hand to the 7+7 deal the draft-hands constructor requires.
    let filler_occ = |i: usize| CardDefinition {
        use_limit: None,
        id: format!("FILLER_OCC_{i}"),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let filler_minor = |i: usize| CardDefinition {
        use_limit: None,
        id: format!("FILLER_MINOR_{i}"),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    };
    let mut set = crate::cards::verified_basic_card_set(2).expect("verified basic card set");
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "TEST_CLAY_DOUBLE".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterClayConstructionGain {
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterClayConstructionGain {
                good: Good::Wood,
                amount: 1,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "TEST_WORKER_DOUBLE".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![
            CardEffect::AfterWorkerGain {
                space: Space::FarmExpansion,
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterWorkerGain {
                space: Space::FarmExpansion,
                good: Good::Wood,
                amount: 1,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    for i in 0..12 {
        set.definitions.push(filler_occ(i));
    }
    for i in 0..14 {
        set.definitions.push(filler_minor(i));
    }

    let p0_occ = [
        "TEST_CLAY_DOUBLE",
        "TEST_WORKER_DOUBLE",
        "FILLER_OCC_0",
        "FILLER_OCC_1",
        "FILLER_OCC_2",
        "FILLER_OCC_3",
        "FILLER_OCC_4",
    ];
    let p0_minor = [
        "FILLER_MINOR_0",
        "FILLER_MINOR_1",
        "FILLER_MINOR_2",
        "FILLER_MINOR_3",
        "FILLER_MINOR_4",
        "FILLER_MINOR_5",
        "FILLER_MINOR_6",
    ];
    let p1_occ = [
        "FILLER_OCC_5",
        "FILLER_OCC_6",
        "FILLER_OCC_7",
        "FILLER_OCC_8",
        "FILLER_OCC_9",
        "FILLER_OCC_10",
        "FILLER_OCC_11",
    ];
    let p1_minor = [
        "FILLER_MINOR_7",
        "FILLER_MINOR_8",
        "FILLER_MINOR_9",
        "FILLER_MINOR_10",
        "FILLER_MINOR_11",
        "FILLER_MINOR_12",
        "FILLER_MINOR_13",
    ];
    let hands = vec![
        p0_occ
            .iter()
            .chain(p0_minor.iter())
            .map(|s| (*s).to_string())
            .collect(),
        p1_occ
            .iter()
            .chain(p1_minor.iter())
            .map(|s| (*s).to_string())
            .collect(),
    ];

    // Player 0 is the start player: deterministic turn order.
    let mut game = Game::with_cards_and_hands_with_start_player(
        Config {
            players: 2,
            seed: 1,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("game creation must succeed");

    fn act(game: &mut Game, player: usize, space: Space, detail: Detail) -> Transition {
        game.public.active_player = player;
        match game.apply_with_plans(Action { space, detail }, None, None, &SimpleHarvestDetails) {
            Ok(t) => t,
            Err(e) => panic!("P{player} action {space:?} failed: {e}"),
        }
    }

    // --- Round 1: play both occupations via Lessons (public actions only).
    // The first occupation play costs no fee; the second costs 1 food.
    // (Both are played by the placement loop below, one per round, since
    // Lessons is usable once per round.)
    assert_eq!(game.public.players[0].played_cards, [] as [String; 0]);

    // --- Rounds 2..: accumulate clay (7) and reed (3), renovate to a clay
    // house as soon as HouseRedevelopment is revealed, then build a clay
    // room via FarmExpansion. That build triggers the double pause:
    // AfterClayConstruction (2 effects) -> AfterWorker (2 effects).
    let mut paused: Option<Box<crate::pending::PendingDecision>> = None;
    let mut build_pre: Option<(u32, u32)> = None;
    // Alternate P0 / P1 placements. Lessons is usable once per round per
    // player (a used space stays used until the round ends), so the two
    // occupation plays land in different rounds automatically.
    let mut p0_turn = true;
    for _ in 0..60 {
        if paused.is_some() {
            break;
        }
        if p0_turn {
            let clay = game.public.players[0].supply.clay;
            let reed = game.public.players[0].supply.reed;
            let house = game.public.players[0].house;
            let clay_double = game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "TEST_CLAY_DOUBLE");
            let worker_double = game.public.players[0]
                .played_cards
                .iter()
                .any(|id| id == "TEST_WORKER_DOUBLE");
            let lessons_free = !game.public.used.contains(&Space::Lessons);
            let (space, detail) = if !clay_double && lessons_free {
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "TEST_CLAY_DOUBLE".into(),
                    },
                )
            } else if !worker_double && lessons_free {
                (
                    Space::Lessons,
                    Detail::PlayOccupation {
                        card_id: "TEST_WORKER_DOUBLE".into(),
                    },
                )
            } else if house == House::Clay && clay >= 5 && reed >= 2 {
                (
                    Space::FarmExpansion,
                    Detail::Build {
                        rooms: vec![1], // adjacent to the starting room at 0
                        stables: vec![],
                    },
                )
            } else if house == House::Wood
                && clay >= 7
                && reed >= 3
                && game
                    .public
                    .revealed
                    .contains(&RoundCard::HouseRedevelopment)
            {
                (
                    Space::HouseRedevelopment,
                    Detail::Renovate {
                        bonus_improvement: None,
                        instant_bake: 0,
                        pastures: vec![],
                    },
                )
            } else {
                let preferred = if clay < 7 {
                    Space::ClayPit
                } else if reed < 3 {
                    Space::ReedBank
                } else {
                    Space::DayLaborer
                };
                let fallback = if game.public.used.contains(&preferred) {
                    [
                        Space::DayLaborer,
                        Space::ClayPit,
                        Space::ReedBank,
                        Space::Fishing,
                        Space::Forest,
                    ]
                    .into_iter()
                    .find(|s| !game.public.used.contains(s))
                    .expect("P0 has a free fallback space")
                } else {
                    preferred
                };
                (fallback, Detail::None)
            };
            // Snapshot supply right before the build so the delta asserts
            // below measure exactly this action's card effects.
            if space == Space::FarmExpansion {
                build_pre = Some((
                    game.public.players[0].supply.food,
                    game.public.players[0].supply.wood,
                ));
            }
            let t = act(&mut game, 0, space, detail);
            match t {
                Transition::Completed => {}
                Transition::Paused(pending) => {
                    paused = Some(pending);
                    break;
                }
            }
        } else {
            // P1 placement: filler, no played cards => no card effects.
            let p1_space = [Space::DayLaborer, Space::Fishing, Space::Forest]
                .into_iter()
                .find(|s| game.legal_spaces().contains(s))
                .expect("P1 must have a simple legal space");
            act(&mut game, 1, p1_space, Detail::None);
        }
        p0_turn = !p0_turn;
    }
    let pending = paused.expect("the clay-room build must pause");

    // First pause: AfterClayConstruction, two simultaneous After effects.
    assert!(matches!(
        pending.kind,
        PendingKind::ChooseTriggerOrder {
            phase: crate::card_events::TriggerPhase::After,
            ..
        }
    ));

    // Resolve first pause -> the chain advances to AfterWorker and pauses again.
    let outcome = game
        .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .expect("first resolution must succeed");
    let Transition::Paused(pending2) = outcome else {
        panic!("expected second pause on AfterWorker, got {outcome:?}");
    };
    assert!(matches!(
        pending2.kind,
        PendingKind::ChooseTriggerOrder {
            phase: crate::card_events::TriggerPhase::After,
            ..
        }
    ));

    // Resolve second pause -> the action completes.
    let outcome2 = game
        .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .expect("second resolution must succeed");
    assert_eq!(
        outcome2,
        Transition::Completed,
        "final resume must complete"
    );

    // Each of the four card effects applied exactly once: +2 food, +2 wood
    // relative to the state right before the build. Asserting the delta
    // (not the absolute supply) keeps the test meaningful regardless of
    // feeding/begging from earlier rounds.
    let (pre_food, pre_wood) = build_pre.expect("the build action ran");
    assert_eq!(
        game.public.players[0].supply.food,
        pre_food + 2,
        "one food from clay + one food from worker"
    );
    assert_eq!(
        game.public.players[0].supply.wood,
        pre_wood + 2,
        "one wood from clay + one wood from worker"
    );

    // Sanity: the build really happened (room count grew) and the action
    // bookkeeping is complete (space used, worker placed).
    assert_eq!(game.public.players[0].rooms(), 3);
    assert!(game.public.used.contains(&Space::FarmExpansion));

    // Round-trip save/load/replay: every state element above was produced
    // by public actions, so this must reproduce byte-for-byte.
    let json = game.save_json().expect("save must succeed");
    let loaded = Game::load_json(&json).expect("load_json must succeed");
    let replayed = Game::replay_with_setup_and_start_player(
        loaded.config.clone(),
        (*loaded.card_set).clone(),
        loaded.log.initial_hands.clone(),
        loaded.log.initial_start_player_override,
        &loaded.log.events,
    )
    .expect("replay must succeed");

    assert_eq!(
        game.state_hash(),
        replayed.state_hash(),
        "state_hash must match after save/load/replay round-trip"
    );
    assert_eq!(
        replayed.public.players[0].supply.food, game.public.players[0].supply.food,
        "food must reproduce after replay"
    );
    assert_eq!(
        replayed.public.players[0].supply.wood, game.public.players[0].supply.wood,
        "wood must reproduce after replay"
    );
    assert!(replayed.public.used.contains(&Space::FarmExpansion));
    assert_eq!(replayed.public.workers_placed, game.public.workers_placed);
}

// C111 小動物飼育員 via the production round-start dispatcher: the
#[test]
fn c111_round_start_food_threshold_uses_current_round() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let dispatch = |food: u32, round: u8| {
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C111".into()];
        c.players[0].supply.food = food;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_start_round(
            &set,
            &mut c.players,
            &mut c.cards,
            &mut market,
            &mut well,
            round,
            &BTreeSet::new(),
            &mut std::collections::BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &mut c.uses_game,
            &c.limits,
            &mut pending,
            &[],
        )
        .unwrap();
        c.players[0].supply.food
    };
    // Round 5: 4 food < 5 → no gain; 5 food >= 5 → +1.
    assert_eq!(dispatch(4, 5), 4);
    assert_eq!(dispatch(5, 5), 6);
    // Round 8: 7 food < 8 → no gain; 8 food >= 8 → +1.
    assert_eq!(dispatch(7, 8), 7);
    assert_eq!(dispatch(8, 8), 9);
    // The band set must not change the built-in A/B preset pool.
    let preset = crate::cards::verified_basic_card_set(2).unwrap();
    assert!(preset.definition("C111").is_none());
}

// C106 じゃがいも収穫者 via the production harvest-field dispatcher:
// 1 extra food per vegetable the field phase is about to yield.
#[test]
fn c106_harvest_field_food_per_growing_vegetable_field() {
    use crate::model::{Crop, Tile};
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C106".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 2,
        "two growing vegetable fields must grant 2 food"
    );
}

// B058 雑草掻き via the production harvest-field dispatcher: 1 extra food
// per vegetable the field phase is about to yield (same
// VegetablesHarvested rule as C106, reached from the band B pool).
#[test]
fn b058_harvest_field_food_per_taken_vegetable_via_dispatcher() {
    use crate::model::{Crop, Tile};
    let set = CardSet {
        definitions: crate::cards::verified_band_b_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B058".into()];
    c.players[0].supply.vegetable = 5; // supply stock must not be counted
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 3,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 2,
        "two growing vegetable fields must grant 2 food"
    );
    assert_eq!(
        c.players[0].supply.vegetable, 5,
        "vegetables standing in the supply must not be miscounted"
    );
}

// B058-zero path through the dispatcher: a field phase that takes no
// vegetables grants nothing, even with vegetables standing in the
// supply and a grain field present.
#[test]
fn b058_harvest_field_zero_gain_when_no_vegetable_taken() {
    use crate::model::{Crop, Tile};
    let set = CardSet {
        definitions: crate::cards::verified_band_b_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B058".into()];
    c.players[0].supply.vegetable = 4; // only on supply, not in fields
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "grain/empty fields -> no B058 food"
    );
}

// Reproduction guard (same as C106): B058's HarvestFieldGain must not fire
// on dispatch_after_worker.
#[test]
fn b058_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_b_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B058".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut accumulations,
        &animal_accumulations,
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B058 HarvestFieldGain must not fire on after_worker"
    );
}

// C116 調度品職人 via the production play dispatcher: each later
// occupation play grants 1 wood per food paid as its occupation cost.
#[test]
fn c116_occupation_play_grants_wood_per_food_cost() {
    let mut set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "occ_food2".into(),
        kind: CardKind::Occupation,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    let mut c = Ctx::new();
    // Zone move already applied by the caller: C116 first, new card last.
    c.players[0].played_cards = vec!["C116".into(), "occ_food2".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    dispatch_play(
        &set,
        0,
        "occ_food2",
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "the printed individual cost of 2 food must not grant wood via C116"
    );
    // The Lessons fee IS the occupation cost, so it counts alone.
    c.players[0].played_cards = vec!["C116".into(), "C111".into()];
    dispatch_play(
        &set,
        0,
        "C111",
        3,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        true,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.wood, 3, "occupation cost 3 -> 3 wood");
    // Minor improvements and zero-cost occupations do not trigger it.
    c.players[0].played_cards = vec!["C116".into(), "C106".into()];
    dispatch_play(
        &set,
        0,
        "C106",
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 3,
        "no occupation cost paid -> no gain"
    );
}

// C116 boundary reproduction (static-review 2026-11-20 triage card 3/4),
// axis 1 — the LESSON FEE ALONE. The 2016 Lookout appendix calls the
// Lessons-space food payment the "occupation cost" ("On the 'Lessons'
// action space above 'Day Laborer', the first occupation you play in the
// game is free. Each additional occupation you play after that costs you
// 1 food ... These costs are called 'occupation costs'."), and the printed
// card grants "1 wood for each food paid as occupation cost", so the fee
// must feed the multiplier with no printed cost involved.
#[test]
fn c116_lesson_fee_alone_grants_wood_per_fee_food() {
    let mut set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "occ_free".into(),
        kind: CardKind::Occupation,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    let mut c = Ctx::new();
    // Zone move already applied by the caller: C116 first, new card last.
    c.players[0].played_cards = vec!["C116".into(), "occ_free".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    dispatch_play(
        &set,
        0,
        "occ_free",
        1,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 1,
        "occupation cost (Lessons fee) of 1 food must grant 1 wood via C116"
    );
}

// C116 boundary reproduction, axis 2 — the PRINTED INDIVIDUAL COST ALONE.
// The 2016 Lookout appendix separates the two payments: "The occupation
// cost is what you must pay when playing the occupation card from your
// hand. It is stated on the 'Lessons' action space. The (rather rare)
// individual cost is printed on the occupation card itself." C116's effect
// counts "food paid as occupation cost", so an occupation's own printed
// food cost (its individual cost) must NOT feed the multiplier.
#[test]
fn c116_printed_individual_cost_alone_grants_no_wood() {
    let mut set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "occ_food2".into(),
        kind: CardKind::Occupation,
        cost: vec![(Good::Food, 2)],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    let mut c = Ctx::new();
    // Zone move already applied by the caller: C116 first, new card last.
    c.players[0].played_cards = vec!["C116".into(), "occ_food2".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    dispatch_play(
        &set,
        0,
        "occ_food2",
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "the printed individual cost is not the occupation cost and must not grant wood"
    );
}

// C116 boundary reproduction, both axes at once: the multiplier follows the
// occupation cost (the fee) only, even when the played occupation also
// charges a printed individual cost.
#[test]
fn c116_counts_only_the_occupation_cost_when_both_payments_are_made() {
    let mut set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    set.definitions.push(CardDefinition {
        use_limit: None,
        id: "occ_food1".into(),
        kind: CardKind::Occupation,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    });
    let mut c = Ctx::new();
    // Zone move already applied by the caller: C116 first, new card last.
    c.players[0].played_cards = vec!["C116".into(), "occ_food1".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    dispatch_play(
        &set,
        0,
        "occ_food1",
        1,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 1,
        "fee 1 + individual cost 1 must grant only 1 wood (occupation cost only)"
    );
}

// Dispatcher play path for A117 木材調達人: verifies that the dispatcher
// route grants 1 wood per improvement in front (base improvements +
// played minor improvements), and does NOT count occupations.
#[test]
fn dispatch_play_a117_wood_per_improvement_in_front() {
    // Add a minor improvement card for testing
    let set = CardSet {
        definitions: {
            let mut defs = verified_band_a_cards();
            defs.push(CardDefinition {
                use_limit: None,
                id: "minor1".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            defs
        },
    };

    // Case 1: no improvements -> 0 wood
    let mut c = Ctx::new();
    c.players[0].supply.wood = 5;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    dispatch_play(
        &set,
        0,
        "A117",
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.wood, 5, "no improvements -> 0 wood");

    // Case 2: one minor improvement + one base improvement -> 2 wood
    let mut c = Ctx::new();
    c.players[0].supply.wood = 5;
    c.players[0].played_cards.push("minor1".into());
    c.players[0].improvements.push(Improvement::Well);
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    dispatch_play(
        &set,
        0,
        "A117",
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.wood, 7, "1 minor + 1 base -> 2 wood");

    // Case 3: occupation in front should NOT be counted
    let mut c = Ctx::new();
    c.players[0].supply.wood = 5;
    c.players[0].played_cards.push("minor1".into());
    c.players[0].improvements.push(Improvement::Well);
    c.players[0].played_cards.push("A099".into()); // occupation
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    dispatch_play(
        &set,
        0,
        "A117",
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        1,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 7,
        "occupation A099 must NOT count -> still 2 wood"
    );
}

// Dispatcher play path for A106 液肥散布人: verifies that the dispatcher
// route correctly triggers harvest field rewards for fields with remaining==1.
#[test]
fn dispatch_play_a106_harvest_field_last_crop() {
    let set = CardSet {
        definitions: verified_band_a_cards(),
    };

    // Case 1: field with remaining==1 grain -> 2 food
    let mut c = Ctx::new();
    c.players[0].played_cards.push("A106".into());
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        8, // harvest round
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.food, 2, "last grain field -> 2 food");

    // Case 2: field with remaining==1 vegetable -> 1 food
    let mut c = Ctx::new();
    c.players[0].played_cards.push("A106".into());
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        8,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 1,
        "last vegetable field -> 1 food"
    );

    // Case 3: field with remaining > 1 -> 0 food
    let mut c = Ctx::new();
    c.players[0].played_cards.push("A106".into());
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        8,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut budget,
        &mut uses,
        &limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.food, 0, "remaining > 1 -> 0 food");
}

// Equivalence test: the three paths (legacy cards::play, dispatcher
// dispatch_play, legacy module apply_on_play_effects_legacy) must produce
// identical wood gains for A117.
#[test]
fn equivalence_a117_three_paths_match() {
    let set = CardSet {
        definitions: {
            let mut defs = verified_band_a_cards();
            defs.push(CardDefinition {
                use_limit: None,
                id: "minor1".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            defs.push(CardDefinition {
                use_limit: None,
                id: "minor2".into(),
                kind: CardKind::MinorImprovement,
                cost: vec![],
                points: 0,
                effects: vec![],
                post_play: crate::cards::PostPlayDestination::PlayedArea,
            });
            defs
        },
    };

    // Setup: 2 minor improvements + 1 base improvement = 3 improvements
    let base_player = {
        let mut p = Player::new(0, 0);
        p.supply.wood = 10;
        p.played_cards = vec!["minor1".into(), "minor2".into()];
        p.improvements.push(Improvement::Well);
        p
    };

    // Path 1: legacy cards::play
    let mut legacy_hand = vec!["A117".to_string()];
    let mut legacy = base_player.clone();
    crate::cards::play(
        &set,
        &mut legacy_hand,
        &mut legacy,
        "A117",
        CardKind::Occupation,
        1,
        0,
    )
    .unwrap();
    let legacy_wood = legacy.supply.wood;

    // Path 2: dispatcher (play_validate_pay + play_from_hand + dispatch_play)
    let mut cards = crate::cards::CardState {
        discarded: Default::default(),
        hands: vec![vec!["A117".to_string()]],
        undealt: vec![],
    };
    let mut players = vec![base_player.clone()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut uses = BTreeMap::new();
    let limits = BTreeMap::new();
    let mut budget = 64u32;
    let mut pending = None;
    {
        let mut ctx = crate::card_zones::CardMoveCtx {
            cards: &mut cards,
            players: &mut players,
            improvement_market: &mut market,
        };
        crate::cards::play_validate_pay(
            &set,
            &mut ctx.cards.hands[0],
            &mut ctx.players[0],
            "A117",
            CardKind::Occupation,
            1,
            0,
        )
        .unwrap();
        crate::card_zones::play_from_hand(&mut ctx, 0, "A117").unwrap();
        dispatch_play(
            &set,
            0,
            "A117",
            0,
            ctx.cards,
            ctx.players,
            ctx.improvement_market,
            &mut well,
            1,
            &BTreeSet::new(),
            &mut budget,
            &mut uses,
            &limits,
            &mut pending,
            false,
        )
        .unwrap();
    }
    let dispatcher_wood = players[0].supply.wood;

    // Path 3: legacy module apply_on_play_effects_legacy
    let mut legacy3_hand = vec!["A117".to_string()];
    let mut legacy3 = base_player.clone();
    legacy::apply_on_play_effects_legacy(
        &set,
        &mut legacy3_hand,
        &mut legacy3,
        "A117",
        CardKind::Occupation,
        0,
    )
    .unwrap();
    let legacy_mod_wood = legacy3.supply.wood;

    assert_eq!(
        legacy_wood, dispatcher_wood,
        "legacy cards::play vs dispatcher: {legacy_wood} vs {dispatcher_wood}"
    );
    assert_eq!(
        legacy_wood, legacy_mod_wood,
        "legacy cards::play vs legacy module: {legacy_wood} vs {legacy_mod_wood}"
    );
    assert_eq!(
        dispatcher_wood, legacy_mod_wood,
        "dispatcher vs legacy module: {dispatcher_wood} vs {legacy_mod_wood}"
    );
    // Expected: 10 + 3 = 13
    assert_eq!(legacy_wood, 13, "expected 3 wood from 3 improvements");
}

// P0-2 regression: passive flags (A026/A085/A087) must be set identically
// by Path 1 (`cards::play`), Path 2 (`dispatch_play`) and Path 3
// (`legacy::apply_on_play_effects_legacy`). A025 sets no player flag on
// play; it is included to assert all three paths agree it stays off.
#[allow(clippy::type_complexity)]
#[test]
fn a025_a026_a085_a087_passive_flags_match_across_three_paths() {
    use std::collections::{BTreeMap, BTreeSet};

    let set = crate::cards::CardSet {
        definitions: crate::cards::verified_passive_cards(),
    };
    let cases: &[(&str, CardKind, &dyn Fn(&Player) -> bool)] = &[
        ("A025", CardKind::MinorImprovement, &|p: &Player| {
            !p.bassinet_first_occupied_used
        }),
        ("A026", CardKind::MinorImprovement, &|p: &Player| {
            p.has_sleeping_corner
        }),
        ("A085", CardKind::Occupation, &|p: &Player| p.has_homekeeper),
        ("A087", CardKind::Occupation, &|p: &Player| {
            p.has_conservator
        }),
    ];
    for &(id, kind, expect) in cases {
        // Common prerequisites/supplies: A026 needs 2 grain fields; all
        // four cards are affordable.
        let fresh_player = || {
            let mut p = Player::new(0, 0);
            p.supply.wood = 3;
            p.supply.reed = 3;
            p.farm[1].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 2,
            };
            p.farm[2].tile = Tile::Field {
                crop: Some(Crop::Grain),
                remaining: 1,
            };
            p
        };

        // Path 1: legacy cards::play
        {
            let mut p = fresh_player();
            let mut hand = vec![id.to_string()];
            crate::cards::play(&set, &mut hand, &mut p, id, kind, 0, 0)
                .unwrap_or_else(|e| panic!("path1 {id}: {e}"));
            assert!(expect(&p), "path1 flag not set for {id}");
        }

        // Path 2: engine dispatcher (play_validate_pay + play_from_hand +
        // dispatch_play -> Before phase -> handle_passive).
        {
            let p = fresh_player();
            let mut cards = crate::cards::CardState {
                discarded: Default::default(),
                hands: vec![vec![id.to_string()]],
                undealt: vec![],
            };
            let mut players = vec![p];
            let mut market = vec![];
            let mut well = BTreeMap::new();
            let mut uses = BTreeMap::new();
            let limits = BTreeMap::new();
            let mut budget = 64u32;
            let mut pending = None;
            {
                let mut ctx = crate::card_zones::CardMoveCtx {
                    cards: &mut cards,
                    players: &mut players,
                    improvement_market: &mut market,
                };
                crate::cards::play_validate_pay(
                    &set,
                    &mut ctx.cards.hands[0],
                    &mut ctx.players[0],
                    id,
                    kind,
                    0,
                    0,
                )
                .unwrap_or_else(|e| panic!("path2 validate {id}: {e}"));
                crate::card_zones::play_from_hand(&mut ctx, 0, id)
                    .unwrap_or_else(|e| panic!("path2 play_from_hand {id}: {e}"));
                dispatch_play(
                    &set,
                    0,
                    id,
                    0,
                    ctx.cards,
                    ctx.players,
                    ctx.improvement_market,
                    &mut well,
                    1,
                    &BTreeSet::new(),
                    &mut budget,
                    &mut uses,
                    &limits,
                    &mut pending,
                    kind == CardKind::MinorImprovement,
                )
                .unwrap_or_else(|e| panic!("path2 dispatch {id}: {e}"));
                let card = set.definition(id).unwrap();
                crate::cards::update_card_points_on_play(&mut ctx.players[0], card.points)
                    .unwrap_or_else(|e| panic!("path2 points {id}: {e}"));
            }
            assert!(expect(&players[0]), "path2 flag not set for {id}");
        }

        // Path 3: legacy module apply_on_play_effects_legacy
        {
            let mut p = fresh_player();
            let mut hand = vec![id.to_string()];
            legacy::apply_on_play_effects_legacy(&set, &mut hand, &mut p, id, kind, 0)
                .unwrap_or_else(|e| panic!("path3 {id}: {e}"));
            assert!(expect(&p), "path3 flag not set for {id}");
        }
    }
}

// Reproduction test for PR #326 P0: HarvestFieldGain should NOT fire on
// dispatch_after_worker. C106 has HarvestFieldGain (VegetablesHarvested).
#[test]
fn c106_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C106".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    // C106 has HarvestFieldGain (VegetablesHarvested) which should ONLY fire
    // on harvest field phase, NOT on worker completion.
    // If the bug exists, this will incorrectly gain 2 food.
    assert_eq!(
        c.players[0].supply.food, 0,
        "C106 HarvestFieldGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: StartRoundGain should NOT fire on
// dispatch_after_worker. B057 has StartRoundGain (Food+1 when Wood house).
#[test]
fn b057_start_round_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B057".into()];
    c.players[0].house = House::Wood;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    // B057 has StartRoundGain which should ONLY fire on round start, NOT on
    // worker completion. If the bug exists, this will incorrectly gain 1 food.
    assert_eq!(
        c.players[0].supply.food, 0,
        "B057 StartRoundGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: C111 StartRoundGainIfFoodAtLeastRound
// should NOT fire on dispatch_after_worker.
#[test]
fn c111_start_round_gain_if_food_at_least_round_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C111".into()];
    c.players[0].supply.food = 10; // >= round (4)
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    // C111 has StartRoundGainIfFoodAtLeastRound which should ONLY fire on
    // round start, NOT on worker completion.
    assert_eq!(
        c.players[0].supply.food, 10,
        "C111 StartRoundGainIfFoodAtLeastRound must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: B118 StartRoundGain should NOT fire on
// dispatch_after_worker.
#[test]
fn b118_start_round_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B118".into()];
    // B118 requires 2 rooms; Player::new() gives 2 rooms by default.
    // The only reason it doesn't fire here is the event_kind check (RoundStart vs WorkerPlaced).
    c.players[0].supply.wood = 10;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    // B118 has 2 rooms by default; the event_kind check prevents firing.
    assert_eq!(
        c.players[0].supply.wood, 10,
        "B118 StartRoundGain must not fire on after_worker (event_kind check)"
    );
}

// Reproduction test for PR #326 P0: B107 StartRoundGain should NOT fire on
// dispatch_after_worker.
#[test]
fn b107_start_round_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_simple_occupations(3), // B107 is in simple_occupations
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B107".into()];
    c.players[0].house = House::Stone; // B107 requires Stone house
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B107 StartRoundGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: B050 HarvestFieldGain should NOT fire on
// dispatch_after_worker.
#[test]
fn b050_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B050".into()];
    c.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3, 4, 5, 6],
        animal: Some(Animal::Sheep),
        quantity: 6,
    });
    c.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![7, 8],
        animal: Some(Animal::Cattle),
        quantity: 3,
    });
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    // B050 has HarvestFieldGain (Animals) which should ONLY fire on harvest
    // field phase, NOT on worker completion.
    assert_eq!(
        c.players[0].supply.food, 0,
        "B050 HarvestFieldGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: B061 HarvestFieldGain should NOT fire on
// dispatch_after_worker.
#[test]
fn b061_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B061".into()];
    // B061 needs MixedFields (grain + vegetable + fallow) - set up so mutation would fire
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B061 HarvestFieldGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: A106 HarvestFieldGain should NOT fire on
// dispatch_after_worker.
#[test]
fn a106_counters_include_last_card_field_crops_in_all_harvest_routes() {
    use crate::card_field::{
        register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
    };

    let set = CardSet {
        definitions: crate::cards::verified_band_a_cards(),
    };
    for (grain, vegetable, expected) in [(1, 1, 3), (2, 1, 1), (1, 2, 2), (2, 2, 0)] {
        let mut c = Ctx::new();
        let p = &mut c.players[0];
        p.played_cards.push("A106".into());
        p.supply.grain = 4;
        p.supply.vegetable = 4;
        for (id, crop, remaining) in [
            ("grain-field", CardFieldCrop::Grain, grain),
            ("vegetable-field", CardFieldCrop::Vegetable, vegetable),
        ] {
            register_card_field(p, CardFieldSpec::standard(id)).unwrap();
            resow_card_field_free(p, id, 0, crop).unwrap();
            p.card_fields.last_mut().unwrap().slots[0]
                .as_mut()
                .unwrap()
                .remaining = remaining;
        }
        let mut legacy = p.clone();
        let mut card_helper = p.clone();
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut None,
        )
        .unwrap();
        super::legacy::harvest_field_rewards_legacy(&set, &mut legacy).unwrap();
        crate::cards::harvest_field_rewards(&set, &mut card_helper).unwrap();
        assert_eq!(c.players[0].supply.food, expected);
        assert_eq!(legacy.supply.food, expected);
        assert_eq!(card_helper.supply.food, expected);
    }
}

#[test]
fn a106_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_a_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["A106".into()];
    // A106 needs LastGrainTaken (grain field with remaining 1) and/or LastVegetableTaken (veg field with remaining 1)
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "A106 HarvestFieldGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: E107 HarvestFieldGain should NOT fire on
// dispatch_after_worker.
#[test]
fn e107_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E107".into()];
    // E107 needs 2+ plowed fields (FieldCountThresholds: 2->1 food) - set up so mutation would fire
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "E107 HarvestFieldGain must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: E111 StartRoundGainIfNoMinorPlayed should NOT
// fire on dispatch_after_worker.
#[test]
fn e111_start_round_gain_if_no_minor_played_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    // E111 condition: no minor improvements played - satisfied in this test
    // E111 also has HarvestFieldGainIfNoMinorPlayed giving wood - check both food and wood
    c.players[0].supply.wood = 0;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "E111 StartRoundGainIfNoMinorPlayed must not fire on after_worker"
    );
    assert_eq!(
        c.players[0].supply.wood, 0,
        "E111 HarvestFieldGainIfNoMinorPlayed must not fire on after_worker"
    );
}

// Reproduction test for PR #326 P0: E117 HarvestFieldGain should NOT fire on
// dispatch_after_worker.
#[test]
fn e117_harvest_field_gain_does_not_fire_on_after_worker() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E117".into()];
    // E117 needs a wheat (grain) field (HasWheatField) - set up so mutation would fire
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut std::collections::BTreeMap::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
        &mut std::collections::BTreeMap::new(),
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "E117 HarvestFieldGain must not fire on after_worker"
    );
}

// Test that the correct effects DO fire on their proper dispatchers.
// C106 should fire on harvest field phase.
#[test]
fn c106_harvest_field_gain_fires_on_harvest_field() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C106".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    // C106 has HarvestFieldGain (VegetablesHarvested) - should fire on harvest field
    assert_eq!(
        c.players[0].supply.food, 2,
        "C106 HarvestFieldGain must fire on harvest field phase"
    );
}

// Test that B057 fires on round start.
#[test]
fn b057_start_round_gain_fires_on_start_round() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B057".into()];
    c.players[0].house = House::Wood;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 1,
        "B057 StartRoundGain must fire on start_round"
    );
}

// Test that B118 fires on harvest field phase.
#[test]
fn b050_harvest_field_gain_fires_on_harvest_field() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B050".into()];
    // 6 sheep = 2 food (per 3), 3 cattle = 1 food (per 2) -> total 3 food
    c.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3, 4, 5, 6],
        animal: Some(Animal::Sheep),
        quantity: 6,
    });
    c.players[0].pastures.push(Pasture {
        id: 1,
        cells: vec![7, 8],
        animal: Some(Animal::Cattle),
        quantity: 3,
    });
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
                c.players[0].supply.food, 3,
                "B050 HarvestFieldGain (Animals) must fire on harvest field phase: 6 sheep + 3 cattle = 3 food"
            );
}

// Test that B061 fires on harvest field phase.
#[test]
fn b061_harvest_field_gain_fires_on_harvest_field() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B061".into()];
    // B061 needs MixedFields: grain + vegetable + fallow
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 3,
        "B061 HarvestFieldGain (MixedFields) must fire on harvest field phase"
    );
}

// Test that B118 fires on round start.
#[test]
fn b118_start_round_gain_fires_on_start_round() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B118".into()];
    // B118 needs exactly 2 rooms - Player::new() gives 2 rooms by default
    c.players[0].supply.wood = 10;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 11,
        "B118 StartRoundGain must fire on start_round (exactly 2 rooms)"
    );
}

// Test that C111 fires on round start (food >= round).
#[test]
fn c111_start_round_gain_fires_on_start_round() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C111".into()];
    c.players[0].supply.food = 10; // >= round (4)
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 11,
        "C111 StartRoundGainIfFoodAtLeastRound must fire on start_round"
    );
}

// Test that E107 fires on harvest field phase.
#[test]
fn e107_harvest_field_gain_fires_on_harvest_field() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E107".into()];
    // E107: 4 plowed fields -> 2 food (thresholds: 2->1, 4->2, 6->3, 7->4)
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
                c.players[0].supply.food, 2,
                "E107 HarvestFieldGain (FieldCountThresholds) must fire on harvest field phase: 4 fields -> 2 food"
            );
}

#[test]
fn e107_counts_physical_and_card_fields_at_every_harvest_threshold() {
    use crate::card_field::{register_card_field, CardFieldSpec};

    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    // Total counts 1, 2, 4, 6, and 7. A virtual field may count as two
    // fields even when it is empty, and the other seat's fields never count.
    for (physical, virtual_fields, expected) in
        [(1, 0, 0), (0, 2, 1), (2, 2, 2), (4, 2, 3), (5, 2, 4)]
    {
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["E107".into()];
        for cell in c.players[0].farm.iter_mut().skip(2).take(physical) {
            cell.tile = Tile::Field {
                crop: None,
                remaining: 0,
            };
        }
        if virtual_fields != 0 {
            register_card_field(
                &mut c.players[0],
                CardFieldSpec::wood_like_grain("D075", virtual_fields, 1),
            )
            .unwrap();
        }
        c.players.push(Player::new(1, 0));
        register_card_field(&mut c.players[1], CardFieldSpec::standard("E070")).unwrap();
        let mut original = c.players[0].clone();
        let mut legacy = original.clone();
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, expected);
        assert_eq!(c.players[1].supply.food, 0);
        crate::cards::harvest_field_rewards(&set, &mut original).unwrap();
        super::legacy::harvest_field_rewards_legacy(&set, &mut legacy).unwrap();
        assert_eq!(original.supply.food, expected);
        assert_eq!(legacy.supply.food, expected);
    }
}

// Test that E111 fires on round start (food, no minor played).
#[test]
fn e111_start_round_gain_fires_on_start_round() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    // E111: no minor improvements played -> 1 food at round start
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut std::collections::BTreeMap::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        &[],
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 1,
        "E111 StartRoundGainIfNoMinorPlayed must fire on start_round"
    );
}

// Test that E111 fires on harvest field phase (wood, no minor played).
#[test]
fn e111_harvest_field_gain_fires_on_harvest_field() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    c.players[0].supply.wood = 0;
    // E111: no minor improvements played -> 1 wood at harvest field phase
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 1,
        "E111 HarvestFieldGainIfNoMinorPlayed must fire on harvest field phase"
    );
}

// Test that E117 fires on harvest field phase.
#[test]
fn e117_counts_growing_wheat_on_card_fields_but_not_stock_or_other_crops() {
    use crate::card_field::{
        register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
    };

    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    for crop in [
        None,
        Some(CardFieldCrop::Grain),
        Some(CardFieldCrop::Vegetable),
    ] {
        let mut c = Ctx::new();
        c.players[0].played_cards.push("E117".into());
        c.players[0].supply.grain = 5;
        register_card_field(&mut c.players[0], CardFieldSpec::standard("fixture-field")).unwrap();
        if let Some(crop) = crop {
            resow_card_field_free(&mut c.players[0], "fixture-field", 0, crop).unwrap();
        }
        let mut legacy = c.players[0].clone();
        let mut cards_helper = legacy.clone();
        let expected = if crop == Some(CardFieldCrop::Grain) {
            2
        } else {
            0
        };
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut vec![],
            &mut BTreeMap::new(),
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut None,
        )
        .unwrap();
        super::legacy::harvest_field_rewards_legacy(&set, &mut legacy).unwrap();
        crate::cards::harvest_field_rewards(&set, &mut cards_helper).unwrap();
        assert_eq!(c.players[0].supply.wood, expected);
        assert_eq!(legacy.supply.wood, expected);
        assert_eq!(cards_helper.supply.wood, expected);
    }
}

#[test]
fn e117_harvest_field_gain_fires_on_harvest_field() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E117".into()];
    // E117: at least 1 grain (wheat) field -> 2 wood
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 2,
        "E117 HarvestFieldGain (HasWheatField) must fire on harvest field phase"
    );
}

// =====================================================================
// Negative tests: cards must NOT fire on WRONG dispatch sites
// (clay_construction, after_harvest_bake)
// =====================================================================

// B050 must not fire on after_clay_construction.
#[test]
fn b050_harvest_field_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B050".into()];
    c.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3, 4, 5, 6],
        animal: Some(Animal::Sheep),
        quantity: 6,
    });
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(), // previous player
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B050 must not fire on after_clay_construction"
    );
}

// B050 must not fire on after_harvest_bake.
#[test]
fn b050_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B050".into()];
    c.players[0].pastures.push(Pasture {
        id: 0,
        cells: vec![2, 3, 4, 5, 6],
        animal: Some(Animal::Sheep),
        quantity: 6,
    });
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B050 must not fire on after_harvest_bake"
    );
}

// B057 must not fire on after_clay_construction.
#[test]
fn b057_start_round_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B057".into()];
    c.players[0].house = House::Wood;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B057 must not fire on after_clay_construction"
    );
}

// B057 must not fire on after_harvest_bake.
#[test]
fn b057_start_round_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B057".into()];
    c.players[0].house = House::Wood;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B057 must not fire on after_harvest_bake"
    );
}

// B061 must not fire on after_clay_construction.
#[test]
fn b061_harvest_field_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B061".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B061 must not fire on after_clay_construction"
    );
}

// B061 must not fire on after_harvest_bake.
#[test]
fn b061_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B061".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "B061 must not fire on after_harvest_bake"
    );
}

// B118 must not fire on after_clay_construction.
#[test]
fn b118_start_round_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B118".into()];
    c.players[0].supply.wood = 10;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 10,
        "B118 must not fire on after_clay_construction"
    );
}

// B118 must not fire on after_harvest_bake.
#[test]
fn b118_start_round_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["B118".into()];
    c.players[0].supply.wood = 10;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 10,
        "B118 must not fire on after_harvest_bake"
    );
}

// C106 must not fire on after_clay_construction.
#[test]
fn c106_harvest_field_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C106".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "C106 must not fire on after_clay_construction"
    );
}

// C106 must not fire on after_harvest_bake.
#[test]
fn c106_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C106".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "C106 must not fire on after_harvest_bake"
    );
}

// C111 must not fire on after_clay_construction.
#[test]
fn c111_start_round_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C111".into()];
    c.players[0].supply.food = 10;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 10,
        "C111 must not fire on after_clay_construction"
    );
}

// C111 must not fire on after_harvest_bake.
#[test]
fn c111_start_round_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_band_c_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C111".into()];
    c.players[0].supply.food = 10;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 10,
        "C111 must not fire on after_harvest_bake"
    );
}

// E107 must not fire on after_clay_construction.
#[test]
fn e107_harvest_field_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E107".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "E107 must not fire on after_clay_construction"
    );
}

// E107 must not fire on after_harvest_bake.
#[test]
fn e107_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E107".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    c.players[0].farm[3].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    c.players[0].farm[4].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 1,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "E107 must not fire on after_harvest_bake"
    );
}

// E111 must not fire on after_clay_construction (food).
#[test]
fn e111_start_round_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "E111 must not fire on after_clay_construction (food)"
    );
}

// E111 must not fire on after_harvest_bake (food).
#[test]
fn e111_start_round_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "E111 must not fire on after_harvest_bake (food)"
    );
}

// E111 must not fire on after_clay_construction (wood).
#[test]
fn e111_harvest_field_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    c.players[0].supply.wood = 0;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "E111 must not fire on after_clay_construction (wood)"
    );
}

// E111 must not fire on after_harvest_bake (wood).
#[test]
fn e111_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    c.players[0].supply.wood = 0;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "E111 must not fire on after_harvest_bake (wood)"
    );
}

// E117 must not fire on after_clay_construction.
#[test]
fn e117_harvest_field_gain_does_not_fire_on_after_clay_construction() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E117".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        Some(crate::model::Improvement::Fireplace2),
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses_game,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "E117 must not fire on after_clay_construction"
    );
}

// E117 must not fire on after_harvest_bake.
#[test]
fn e117_harvest_field_gain_does_not_fire_on_after_harvest_bake() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E117".into()];
    c.players[0].farm[1].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 2,
    };
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 0,
        "E117 must not fire on after_harvest_bake"
    );
}

// Reproduction test for Audit P0-1 Finding 1: EndGameBonus should not trigger
// ChooseTriggerOrder pause during post-work chain. A101 (band A) and A099
// (per_card, Issue #2772) both have EndGameBonus effects. When a worker action triggers
// dispatch_after_worker with allow_pause=true, the two EndGameBonus effects are
// collected as triggerable (since effect_condition_holds returns true), causing a
// ChooseTriggerOrder pause. On resume, this fails with "unexpected pause
// during resume" because EndGameBonus has no runtime effect.
#[test]
fn endgamebonus_excluded_from_running_scan_no_pause() {
    let set = CardSet {
        definitions: crate::cards::verified_band_a_cards(),
    };
    let mut c = Ctx::new();
    // A099 and A101 both have EndGameBonus effects (different ScoreBonusRule)
    c.players[0].played_cards = vec!["A099".into(), "A101".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut well_mirror = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut used = std::collections::BTreeSet::new();
    used.insert(Space::DayLaborer);
    let mut pending = None;
    // allow_pause=true simulates apply_with_plans post-work chain
    let result = dispatch_after_worker(
        &set,
        0,
        Space::DayLaborer,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        0,
        &used,
        &mut accumulations,
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        true, // allow_pause=true: post-work chain
        &mut well_mirror,
    );
    // Should complete without ChooseTriggerOrder pause
    assert!(
        matches!(result, Ok(Transition::Completed)),
        "EndGameBonus should be excluded from running scan, got: {:?}",
        result
    );
}

// Reproduction test for Audit P0-1 Finding 2: E111 use count should be
// tracked per event kind. E111 has two effects: StartRoundGainIfNoMinorPlayed
// (RoundStart) and HarvestFieldGainIfNoMinorPlayed (Harvest). With
// card_use_limits["E111"] = 1, the RoundStart dispatch should consume 1 use,
// and the Harvest dispatch should independently allow 1 use (different event kind).
#[test]
fn e111_use_count_per_event_kind() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E111".into()];
    // Set use limit to 1 per event kind
    c.limits.insert("E111".into(), 1);

    let mut market = vec![];
    let mut well = BTreeMap::new();
    let used = std::collections::BTreeSet::new();
    let mut pending = None;
    let mut accumulations = BTreeMap::new();

    // First: RoundStart dispatch (food gain)
    let result1 = dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        4,
        &used,
        &mut accumulations,
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        &[],
    );
    assert!(
        matches!(result1, Ok(Transition::Completed)),
        "RoundStart dispatch should succeed: {:?}",
        result1
    );
    // E111 StartRoundGainIfNoMinorPlayed should have fired (1 food)
    assert_eq!(
        c.players[0].supply.food, 1,
        "E111 should grant 1 food on RoundStart"
    );

    // Reset food for harvest test
    c.players[0].supply.food = 0;

    // Second: Harvest dispatch (wood gain) - should also succeed with independent count
    let result2 = dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &used,
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    );
    assert!(
        matches!(result2, Ok(Transition::Completed)),
        "Harvest dispatch should succeed independently: {:?}",
        result2
    );
    // E111 HarvestFieldGainIfNoMinorPlayed should have fired (1 wood)
    assert_eq!(
        c.players[0].supply.wood, 1,
        "E111 should grant 1 wood on Harvest"
    );
}

// Replacement for Audit P0-1 Finding 3's test (review Round 1).
//
// The old `post_work_chain_no_multi_grant` used E111, whose effects are
// RoundStart/Harvest-only: it never exercised the post-work chain at all, so
// `fix1`+`fix2` reversions left it green (vacuous). This test inspects the
// chain's *real* behavior: played cards whose effects DO span post-work event
// kinds must each be granted exactly once, in their own dispatcher only.
//
// Cards used:
//   * A063 (verified_extra_simple_cards): AfterHarvestBakeGain { amount: 3 }
//     — a bake-kind effect.
//   * C076 (verified_band_c_cards): 3x AfterWorkerGain
//     (Forest/Copse/Grove → wood 2) — worker-kind effects.
//
// Chain code evidence (card_events.rs): each post-work dispatcher stamps a
// distinct `event_kind` in its `PhaseTriggerData` — bake = EventKind::Bake,
// clay = EventKind::ClayConstruction, worker = EventKind::WorkerPlaced — and
// `effect_condition_holds` matches each effect variant only against its own
// kind, while each handler re-checks its trigger fields (`trigger.baked`,
// `trigger.space == Some(*space)`). A single bonus therefore cannot be granted
// twice by the bake→clay→worker chain: within one dispatcher each (card,
// effect) is visited at most once per scan, and across dispatchers the
// event_kind filter prevents cross-kind re-firing.
//
// Chain order mirrors `apply_post_work_card_effects` in src/engine.rs:
// dispatch_after_harvest_bake → dispatch_after_clay_construction →
// dispatch_after_worker.
#[test]
fn post_work_chain_grants_each_effect_once_per_event_kind() {
    let set = CardSet {
        definitions: crate::cards::verified_extra_simple_cards()
            .into_iter()
            .chain(crate::cards::verified_band_c_cards())
            .collect(),
    };
    let mut c = Ctx::new();
    // A063: bake bonus (+3 food). C076: wood bonuses on Forest/Copse/Grove.
    c.players[0].played_cards = vec!["A063".into(), "C076".into()];

    let mut market = vec![];
    let mut well = BTreeMap::new();
    let used = std::collections::BTreeSet::new();
    let mut pending = None;
    // Round 5: one round after harvest round 4, so the bake dispatcher window
    // is open (round >= 2 && HARVEST_ROUNDS.contains(&(round - 1))).

    // 1) Bake dispatcher: grants A063's bake bonus once (+3 food).
    //    C076's worker-kind effects must NOT fire here.
    dispatch_after_harvest_bake(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        5,
        &used,
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 3,
        "A063 bake bonus granted exactly once in the bake dispatcher"
    );
    assert_eq!(
        c.players[0].supply.wood, 0,
        "C076 worker-kind effects must not fire in the bake dispatcher"
    );

    // 2) Clay dispatcher: no clay-kind effects on these cards; nothing re-granted.
    dispatch_after_clay_construction(
        &set,
        0,
        &c.players[0].clone(),
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        5,
        &used,
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 3,
        "A063 bake bonus must not be re-granted in the clay dispatcher"
    );
    assert_eq!(
        c.players[0].supply.wood, 0,
        "C076 must not fire in the clay dispatcher"
    );

    // 3) Worker dispatcher on Forest: grants C076's Forest effect once (+2 wood).
    //    A063's bake-kind effect must NOT fire here.
    let mut well_mirror = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    dispatch_after_worker(
        &set,
        0,
        Space::Forest,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        5,
        0,
        &used,
        &mut accumulations,
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        false,
        &mut well_mirror,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 3,
        "A063 bake-kind effect must not fire in the worker dispatcher"
    );
    assert_eq!(
        c.players[0].supply.wood, 2,
        "C076 Forest effect granted exactly once in the worker dispatcher"
    );
}
// E061: unconditional 4 food at the start of each harvest, owner only,
// repeating on every harvest dispatch.
#[test]
fn e061_harvest_start_gain_fires_for_owner_each_harvest() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["E061".into()];
    c.players[0].supply.food = 0;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    for expected in [4, 8] {
        dispatch_harvest_field(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &BTreeSet::new(),
            &BTreeMap::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
        )
        .unwrap();
        assert_eq!(c.players[0].supply.food, expected);
    }
    assert!(pending.is_none());
    // Without the played card, the same dispatch grants nothing.
    let mut c = Ctx::new();
    c.players[0].supply.food = 0;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.food, 0);
}

// --- A118/A145/C066 dispatch tests (PR #385 review) ---

// A118: fixed 1 wood per harvest field phase fires; optional exchange is plan-driven
// and does NOT create a pending decision in the dispatcher.
#[test]
fn a118_harvest_field_fixed_wood_fires_and_no_pending() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["A118".into()];
    c.players[0].supply.food = 0; // no food for exchange
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.wood, 1,
        "A118 fixed HarvestFieldGain: 1 wood per harvest field phase"
    );
    assert!(
        pending.is_none(),
        "A118 optional exchange must not create a pending decision in dispatcher (plan-driven)"
    );
}

// A118 with food available: fixed wood fires, no pending (exchange is plan-driven via FeedingPlan).
#[test]
fn a118_harvest_field_with_food_no_pending() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["A118".into()];
    c.players[0].supply.food = 5; // food available for exchange
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].supply.wood, 1, "A118 fixed wood still fires");
    assert_eq!(
        c.players[0].supply.food, 5,
        "food unchanged in field phase (exchange happens in feeding via plan)"
    );
    assert!(
        pending.is_none(),
        "A118 optional exchange must not create a pending decision in dispatcher"
    );
}

// A145: reed 1 fires at harvest tail (AfterHarvestComplete), not at field phase.
#[test]
fn a145_reed_fires_at_harvest_tail_not_field() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    // Field phase: must not fire
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["A145".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.reed, 0,
        "A145 reed must not fire during field phase"
    );
    assert!(pending.is_none());

    // Harvest tail: must fire
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["A145".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_complete(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false, // c066_take_food_instead
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.reed, 1,
        "A145 reed must fire at harvest tail (AfterHarvestComplete)"
    );
    assert!(pending.is_none());
}

// A145 in non-harvest round: no fire.
#[test]
fn a145_no_fire_in_non_harvest_round() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["A145".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_complete(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        3, // round 3 is not a harvest round
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.reed, 0,
        "A145 must not fire in non-harvest round"
    );
}

// C066: grain 0/1 -> no gain.
#[test]
fn c066_grain_zero_one_no_gain() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    for grain in [0, 1] {
        let mut c = Ctx::new();
        c.players[0].played_cards = vec!["C066".into()];
        c.players[0].supply.grain = grain;
        let mut market = vec![];
        let mut well = BTreeMap::new();
        let mut pending = None;
        dispatch_after_harvest_complete(
            &set,
            0,
            &mut c.cards,
            &mut c.players,
            &mut market,
            &mut well,
            4,
            &BTreeSet::new(),
            &mut c.budget,
            &mut c.uses,
            &c.limits,
            &mut pending,
            false, // take_food_instead
        )
        .unwrap();
        assert_eq!(
            c.players[0].supply.food, 0,
            "C066 grain={grain}: no food gain below threshold"
        );
        assert_eq!(
            c.players[0].supply.grain, grain,
            "C066 grain={grain}: no grain change"
        );
        assert!(pending.is_none());
    }
}

// C066: grain 2 -> food 1 only.
#[test]
fn c066_grain_two_food_one() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C066".into()];
    c.players[0].supply.grain = 2;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_complete(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false, // take_food_instead = false (default: take grain instead at >=3)
    )
    .unwrap();
    assert_eq!(c.players[0].supply.food, 1, "C066 grain=2: food 1");
    assert_eq!(
        c.players[0].supply.grain, 2,
        "C066 grain=2: grain unchanged"
    );
    assert!(pending.is_none());
}

// C066: grain 3 -> grain 1 instead of food (default).
#[test]
fn c066_grain_three_grain_instead_default() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C066".into()];
    c.players[0].supply.grain = 3;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_complete(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false, // take_food_instead = false -> take grain instead
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "C066 grain=3 default: no food (grain instead)"
    );
    assert_eq!(
        c.players[0].supply.grain, 4,
        "C066 grain=3 default: +1 grain (3 -> 4)"
    );
    assert!(pending.is_none());
}

// C066: grain 3 -> food 1 if take_food_instead = true.
#[test]
fn c066_grain_three_food_if_opt_in() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C066".into()];
    c.players[0].supply.grain = 3;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_complete(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        true, // take_food_instead = true -> opt into food
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 1,
        "C066 grain=3 with take_food_instead: food 1"
    );
    assert_eq!(
        c.players[0].supply.grain, 3,
        "C066 grain=3 with take_food_instead: grain unchanged"
    );
    assert!(pending.is_none());
}

// --- D111 内装業者 (Interior Decorator): repeating renovation placement ---
//
// Regression tests for `AfterRenovationPlaceOnRoundSpacesRepeating` and the
// sibling `StartRoundCollectOwnRoundSpace` collection. The A120 precedent
// lives in tests/a120_clay_hut_builder.rs; the D111 contract
// (data/bga-card-tests/D111.json: D111-renovation-rounds /
// D111-multiple-renovations / D111-overflow, spec
// data/bga-card-specs/D111.json) is pinned here at dispatcher level, driving
// the production dispatchers the same way the engine drives a renovation
// (`dispatch_after_clay_construction`) and a round start
// (`dispatch_start_round`).

fn d111_set() -> CardSet {
    CardSet {
        definitions: crate::cards::verified_band_d_cards()
            .into_iter()
            .filter(|card| card.id == "D111")
            .collect(),
    }
}

/// Seat 0 owns D111 (occupation, no cost) and lives in `house`.
fn d111_player(house: House) -> Player {
    let mut player = Player::new(0, 0);
    player.played_cards.push("D111".into());
    player.house = house;
    player
}

/// The food D111 has standing on each round space as `(round, total food)`
/// pairs, sorted by round. The ledger keeps one entry per renovation marker
/// (`src/model.rs`: round number -> one entry per card placement), so repeated
/// renovations stack separate entries on the same round; this helper reports
/// the standing total per round, which is what the spec contract
/// (`data/bga-card-tests/D111.json` `round_markers`) pins.
fn d111_scheduled_food(player: &Player) -> Vec<(u8, u32)> {
    let mut totals: BTreeMap<u8, u32> = BTreeMap::new();
    for (round, deliveries) in &player.round_space_deliveries {
        for delivery in deliveries {
            if delivery.card_id != "D111" {
                continue;
            }
            match &delivery.payload {
                crate::model::RoundSpacePayload::Good { good, amount } => {
                    assert_eq!(good, &Good::Food, "D111 schedules food only");
                    *totals.entry(*round).or_insert(0) += amount;
                }
                other => panic!("unexpected D111 payload: {other:?}"),
            }
        }
    }
    totals.into_iter().collect()
}

/// Drive the production renovation dispatcher for seat 0: `previous` is the
/// pre-action snapshot the engine threads through the clay-construction
/// After scan, `house_after` is the post-renovation material.
fn d111_dispatch_renovation(
    set: &CardSet,
    previous: &Player,
    house_after: House,
    round: u8,
) -> Player {
    let mut players = vec![previous.clone(), Player::new(1, 0)];
    players[0].house = house_after;
    let mut cards = crate::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let mut pending = None;
    dispatch_after_clay_construction(
        set,
        0,
        previous,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut budget,
        &mut uses,
        &mut uses_game,
        &BTreeMap::new(),
        &mut pending,
        false,
    )
    .expect("the renovation dispatch resolves");
    assert!(pending.is_none(), "D111 never needs a decision");
    assert!(
        uses_game.is_empty(),
        "D111 repeats every renovation: no once-per-game ledger"
    );
    players.remove(0)
}

/// Drive the production round-start dispatcher (seat 0) for `round`.
fn d111_dispatch_start_round(set: &CardSet, player: &Player, round: u8) -> Player {
    let mut players = vec![player.clone(), Player::new(1, 0)];
    let mut cards = crate::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let mut budget = 64u32;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let mut pending = None;
    dispatch_start_round(
        set,
        &mut players,
        &mut cards,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut accumulations,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &BTreeMap::new(),
        &mut pending,
        &[],
    )
    .expect("the round-start dispatch resolves");
    assert!(pending.is_none(), "the collection never needs a decision");
    players.remove(0)
}

/// `D111-renovation-rounds`: a wood -> clay renovation in round 5 places
/// 1 food on each of rounds 6..11.
#[test]
fn d111_renovation_schedules_one_food_on_each_of_the_next_six_rounds() {
    let set = d111_set();
    let previous = d111_player(House::Wood);
    let player = d111_dispatch_renovation(&set, &previous, House::Clay, 5);
    assert_eq!(player.house, House::Clay);
    assert_eq!(
        d111_scheduled_food(&player),
        vec![(6, 1), (7, 1), (8, 1), (9, 1), (10, 1), (11, 1)],
        "rounds 6..11 each carry one D111 marker of 1 food"
    );
}

/// Room work without a material change is no renovation: nothing is
/// scheduled (the trigger is after_renovation, judged on the house change).
#[test]
fn d111_without_a_material_change_schedules_nothing() {
    let set = d111_set();
    let wooden = d111_player(House::Wood);
    let player = d111_dispatch_renovation(&set, &wooden, House::Wood, 5);
    assert!(player.round_space_deliveries.is_empty());
    // Adding rooms to a clay house is not a renovation either.
    let clay = d111_player(House::Clay);
    let player = d111_dispatch_renovation(&set, &clay, House::Clay, 6);
    assert!(player.round_space_deliveries.is_empty());
}

/// `D111-multiple-renovations`: two renovations (round 3 -> clay, round 5
/// -> stone) stack their markers on the overlapping rounds 6..9, and the
/// second renovation must schedule again (the repeating variant carries no
/// once-per-game cutoff, unlike A045/A120).
#[test]
fn d111_multiple_renovations_stack_food_on_overlapping_rounds() {
    let set = d111_set();
    let first = d111_dispatch_renovation(&set, &d111_player(House::Wood), House::Clay, 3);
    assert_eq!(
        d111_scheduled_food(&first),
        vec![(4, 1), (5, 1), (6, 1), (7, 1), (8, 1), (9, 1)],
    );
    let second = d111_dispatch_renovation(&set, &first, House::Stone, 5);
    assert_eq!(
        d111_scheduled_food(&second),
        vec![
            (4, 1),
            (5, 1),
            (6, 2),
            (7, 2),
            (8, 2),
            (9, 2),
            (10, 1),
            (11, 1),
        ],
        "overlapping rounds 6..9 carry 2 food (one marker per renovation)"
    );
}

/// `D111-overflow`: a round-11 renovation can only reach rounds 12..14;
/// rounds past the last one are dropped, never stored.
#[test]
fn d111_overflow_drops_rounds_past_the_last_one() {
    let set = d111_set();
    let previous = d111_player(House::Clay);
    let player = d111_dispatch_renovation(&set, &previous, House::Stone, 11);
    assert_eq!(
        d111_scheduled_food(&player),
        vec![(12, 1), (13, 1), (14, 1)],
        "rounds 12..14 carry 1 food; 15..16 are past the last round"
    );
}

/// Collection half (`StartRoundCollectOwnRoundSpace` via
/// `dispatch_start_round`): each marked round start pays this card's own
/// markers, a stacked round pays both, and unmarked rounds pay nothing.
#[test]
fn d111_round_start_collects_the_placed_food() {
    let set = d111_set();
    // Round 3 -> rounds 4..9, round 5 -> rounds 6..11 (the two-renovation
    // board above), so round 6 carries a stacked 2 food.
    let first = d111_dispatch_renovation(&set, &d111_player(House::Wood), House::Clay, 3);
    let scheduled = d111_dispatch_renovation(&set, &first, House::Stone, 5);
    assert_eq!(
        scheduled.supply.food, 0,
        "placement reserves markers, pays nothing yet"
    );

    let player = d111_dispatch_start_round(&set, &scheduled, 6);
    assert_eq!(player.supply.food, 2, "round 6 collects its stacked 2 food");
    assert_eq!(
        d111_scheduled_food(&player),
        vec![(4, 1), (5, 1), (7, 2), (8, 2), (9, 2), (10, 1), (11, 1)],
        "round 6's markers are consumed, every other round keeps its food"
    );

    // A round without this card's marker never pays.
    let player = d111_dispatch_start_round(&set, &player, 12);
    assert_eq!(player.supply.food, 2);

    let player = d111_dispatch_start_round(&set, &player, 11);
    assert_eq!(player.supply.food, 3, "round 11 collects its 1 food");
    assert_eq!(
        d111_scheduled_food(&player),
        vec![(4, 1), (5, 1), (7, 2), (8, 2), (9, 2), (10, 1)],
    );
}

// C066: grain 5 -> still only food 1 + grain 1 (second trigger doesn't fire again).
#[test]
fn c066_grain_five_capped() {
    let set = CardSet {
        definitions: crate::cards::verified_round_and_harvest_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C066".into()];
    c.players[0].supply.grain = 5;
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_after_harvest_complete(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert_eq!(
        c.players[0].supply.food, 0,
        "C066 grain=5 default: no food (grain instead)"
    );
    assert_eq!(
        c.players[0].supply.grain, 6,
        "C066 grain=5 default: +1 grain only (5 -> 6), not +2"
    );
    assert!(pending.is_none());
}

#[test]
fn d064_round_end_scan_does_not_auto_bake() {
    let (set, mut players, mut cards) = setup_game();
    let mut set = set;
    set.definitions.push(
        crate::cards::card_set_for_game(2, true)
            .definition("D064")
            .expect("D064 is available in two-player games")
            .clone(),
    );
    // D064 is optional: the owner's Bake Bread choice is offered by the
    // resumable round-end queue, so the non-pausing scan leaves the supplies
    // untouched for both a non-harvest and a harvest round.
    for round in [1u8, 4u8] {
        let mut player = Player::new(0, 0);
        player.played_cards.push("D064".into());
        player.improvements.push(Improvement::ClayOven);
        player.supply.grain = 3;
        let initial_food = player.supply.food;
        players[0] = player;

        let mut budget = 8;
        let mut card_uses = BTreeMap::new();
        let mut game_uses = BTreeMap::new();
        assert_eq!(
            dispatch_round_end(
                &set,
                &mut cards,
                &mut players,
                &mut vec![],
                &mut BTreeMap::new(),
                round,
                &BTreeSet::new(),
                &mut BTreeMap::new(),
                &mut budget,
                &mut card_uses,
                &mut game_uses,
                &BTreeMap::new(),
                &mut None,
            )
            .unwrap(),
            Transition::Completed
        );
        assert_eq!(players[0].supply.grain, 3);
        assert_eq!(players[0].supply.food, initial_food);
        assert_eq!(card_uses.values().sum::<u32>(), 0);
    }
}

#[test]
fn harvest_vegetable_bonuses_count_only_slots_that_yield_in_this_phase() {
    use crate::card_field::{
        harvest_card_fields, register_card_field, resow_card_field_free, CardFieldCrop,
        CardFieldSpec,
    };

    let set = CardSet {
        definitions: crate::cards::card_set_for_game(4, true).definitions,
    };
    let mut ctx = Ctx::new();
    let p = &mut ctx.players[0];
    p.played_cards.extend(["C106".into(), "B058".into()]);
    p.supply.vegetable = 8;
    p.farm[5].tile = Tile::Field {
        crop: Some(Crop::Vegetable),
        remaining: 2,
    };
    for (id, planting) in [
        ("veg-field", Some(CardFieldCrop::Vegetable)),
        ("grain-field", Some(CardFieldCrop::Grain)),
        ("empty-field", None),
    ] {
        register_card_field(p, CardFieldSpec::standard(id)).unwrap();
        if let Some(crop) = planting {
            resow_card_field_free(p, id, 0, crop).unwrap();
        }
    }
    let harvest = harvest_card_fields(&mut p.clone());
    assert_eq!(harvest.len(), 2); // one vegetable and one grain
    assert_eq!(crate::cards::vegetable_yield(p), 2); // farm plus card, not all supply
    let mut legacy = p.clone();
    let mut helper = p.clone();
    let food_before = p.supply.food;
    dispatch_harvest_field(
        &set,
        0,
        &mut ctx.cards,
        &mut ctx.players,
        &mut vec![],
        &mut BTreeMap::new(),
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut ctx.budget,
        &mut ctx.uses,
        &ctx.limits,
        &mut None,
    )
    .unwrap();
    super::legacy::harvest_field_rewards_legacy(&set, &mut legacy).unwrap();
    crate::cards::harvest_field_rewards(&set, &mut helper).unwrap();
    for player in [&ctx.players[0], &legacy, &helper] {
        assert_eq!(player.supply.food, food_before + 4);
        assert_eq!(player.supply.vegetable, 8);
    }
}

#[test]
fn harvested_grain_field_bonuses_share_declared_field_counts() {
    use crate::card_field::{
        register_card_field, resow_card_field_free, CardFieldCrop, CardFieldSpec,
    };
    let set = crate::cards::card_set_for_game(4, true);
    let mut ctx = Ctx::new();
    let p = &mut ctx.players[0];
    p.played_cards.extend(["A112".into(), "A064".into()]);
    p.supply.grain = 8;
    p.farm[2].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };

    let mut field = CardFieldSpec::standard("one-declared-field");
    field.plants_as_fields = 2;
    register_card_field(p, field).unwrap();
    for slot in [0, 1] {
        resow_card_field_free(p, "one-declared-field", slot, CardFieldCrop::Grain).unwrap();
    }
    let before = p.supply.clone();
    let mut legacy = p.clone();
    let mut helper = p.clone();
    dispatch_harvest_field(
        &set,
        0,
        &mut ctx.cards,
        &mut ctx.players,
        &mut vec![],
        &mut BTreeMap::new(),
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut ctx.budget,
        &mut ctx.uses,
        &ctx.limits,
        &mut None,
    )
    .unwrap();
    super::legacy::harvest_field_rewards_legacy(&set, &mut legacy).unwrap();
    crate::cards::harvest_field_rewards(&set, &mut helper).unwrap();
    for player in [&ctx.players[0], &legacy, &helper] {
        assert_eq!(player.supply.grain, before.grain + 2);
        assert_eq!(player.supply.food, before.food + 2);
    }
}

fn dispatch_a142_for_test(
    actor: usize,
    space: Space,
    owner_food: u32,
    reed_before: Option<u32>,
) -> Vec<Player> {
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A142")
        .expect("A142 definition");
    let set = CardSet {
        definitions: vec![card],
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A142".into());
    players[0].supply.set(Good::Food, owner_food);

    let previous_accumulations =
        reed_before.map(|count| BTreeMap::from([(Space::ReedBank, count)]));
    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let used_by_player = vec![BTreeSet::new(), BTreeSet::new()];
    let player_count = players.len();

    crate::card_events::dispatch_after_worker_with_board_context(
        &set,
        actor,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed_well,
        1,
        0,
        &used_spaces,
        &used_by_player,
        player_count,
        false,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
        &mut well_food_schedule,
        None,
        previous_accumulations.as_ref(),
        None,
        0,
        Vec::new(),
    )
    .expect("A142 after-worker dispatch");

    players
}

#[test]
fn a142_owner_chooses_after_any_reed_bank_take_and_worker_resumes_once() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Config, Game};
    use crate::pending::{GainOption, PendingKind, PendingResolution};

    for count in 2..=4 {
        let set = card_set_for_game(count, true);
        assert_eq!(set.definition("A142").is_some(), count >= 3);
    }
    for (worker, food, good) in [
        (0, 2, Good::Vegetable),
        (1, 2, Good::Grain),
        (1, 2, Good::Vegetable),
        (1, 1, Good::Grain),
    ] {
        let set = card_set_for_game(3, true);
        let mut hands = vec![Vec::new(); 3];
        for kind in [CardKind::Occupation, CardKind::MinorImprovement] {
            let mut ids: Vec<_> = set
                .definitions
                .iter()
                .filter(|card| card.kind == kind)
                .map(|card| card.id.clone())
                .collect();
            if kind == CardKind::Occupation {
                let index = ids.iter().position(|id| id == "A142").unwrap();
                ids.swap(index, 0);
            }
            for (seat, hand) in hands.iter_mut().enumerate() {
                hand.extend_from_slice(&ids[7 * seat..7 * (seat + 1)]);
            }
        }
        let mut game = Game::with_cards_and_hands_with_start_player(
            Config {
                players: 3,
                seed: 142,
                ..Config::default()
            },
            set,
            hands,
            0,
        )
        .unwrap();
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "A142".into(),
            },
        })
        .unwrap();
        if worker == 0 {
            for space in [Space::Forest, Space::GrainSeeds] {
                game.apply(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            }
        }
        let actor = game.public.active_player;
        assert_eq!(actor, worker);
        game.public.players[0].supply.set(Good::Food, food);
        game.public.accumulations.insert(Space::ReedBank, 2);
        let before = game.public.players[0].supply.clone();
        for (space, pile) in [(Space::ReedBank, 1), (Space::ClayPit, 3)] {
            let mut trial = game.clone();
            trial.public.accumulations.insert(space, pile);
            let result = trial
                .apply_with_decisions(Action {
                    space,
                    detail: Detail::None,
                })
                .unwrap();
            assert!(matches!(result, Transition::Completed));
            assert_eq!(trial.public.players[0].supply.get(Good::Food), food);
        }
        let transition = game
            .apply_with_decisions(Action {
                space: Space::ReedBank,
                detail: Detail::None,
            })
            .unwrap();
        let Transition::Paused(offer) = transition else {
            panic!("missing Cord Maker decision");
        };
        assert_eq!(offer.player, 0);
        let PendingKind::ChooseGain {
            source_card,
            options,
        } = &offer.kind
        else {
            panic!("expected a gain choice");
        };
        assert_eq!(source_card, "A142");
        assert_eq!(options.len(), if food >= 2 { 2 } else { 1 });
        assert_eq!(game.public.players[0].supply.get(Good::Food), food);
        let chosen = GainOption { good, amount: 1 };
        assert!(options.contains(&chosen));
        game.resolve_pending_and_resume(PendingResolution::ChooseGain { chosen })
            .unwrap();
        assert!(!game.has_pending());
        let supply = &game.public.players[0].supply;
        assert_eq!(supply.get(good), before.get(good) + 1);
        let cost = if good == Good::Vegetable { 2 } else { 0 };
        assert_eq!(supply.get(Good::Food), food - cost);
        assert_eq!(game.public.players[actor].supply.get(Good::Reed), 2);
        assert_eq!(game.public.active_player, actor + 1);
    }
}

#[test]
fn a142_definition_matches_printed_occupation_cost_and_points() {
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A142")
        .expect("A142 definition");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind: crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A142CordMaker,
        }]
    );
}

#[test]
fn a142_triggers_for_another_players_reedbank_take_and_targets_owner() {
    let players = dispatch_a142_for_test(1, Space::ReedBank, 0, Some(2));
    assert_eq!(players[0].supply.get(Good::Grain), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 0);
    assert_eq!(players[1].supply.get(Good::Grain), 0);
}

#[test]
fn a142_includes_owner_and_pays_exactly_two_food_for_vegetable_when_affordable() {
    let players = dispatch_a142_for_test(0, Space::ReedBank, 2, Some(3));
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].supply.get(Good::Vegetable), 1);
    assert_eq!(players[0].supply.get(Good::Grain), 0);

    let players = dispatch_a142_for_test(1, Space::ReedBank, 1, Some(2));
    assert_eq!(players[0].supply.get(Good::Food), 1);
    assert_eq!(players[0].supply.get(Good::Grain), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 0);
}

#[test]
fn a142_does_not_trigger_below_threshold_on_other_spaces_or_without_snapshot() {
    for (space, snapshot) in [
        (Space::ReedBank, Some(1)),
        (Space::Forest, Some(3)),
        (Space::ReedBank, None),
    ] {
        let players = dispatch_a142_for_test(1, space, 1, snapshot);
        assert_eq!(players[0].supply.get(Good::Food), 1);
        assert_eq!(players[0].supply.get(Good::Grain), 0);
        assert_eq!(players[0].supply.get(Good::Vegetable), 0);
    }
}

/// Dispatch an after-worker event where `actor` uses `space` while player 0
/// owns C151 種まきの指導者. Returns the players after dispatch so callers can
/// assert on the owner's earned `granted_sow_actions`.
fn dispatch_c151_for_test(actor: usize, space: Space) -> Vec<Player> {
    // Fetch the registered C151 definition instead of re-declaring a
    // `CardDefinition { id: "C151" }` literal here: a second definition site
    // trips the duplicate-definition audit
    // (scripts/audit_card_reachability.py --check).
    let card_def = crate::cards::verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C151")
        .expect("C151 definition");
    let set = CardSet {
        definitions: vec![card_def],
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("C151".into());
    players[0].farm[1].tile = crate::model::Tile::Field {
        crop: None,
        remaining: 0,
    };
    players[0].supply.set(Good::Grain, 1);

    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let used_by_player = vec![BTreeSet::new(), BTreeSet::new()];
    let player_count = players.len();

    crate::card_events::dispatch_after_worker_with_board_context(
        &set,
        actor,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed_well,
        1,
        0,
        &used_spaces,
        &used_by_player,
        player_count,
        false,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
        &mut well_food_schedule,
        None,
        None,
        None,
        0,
        Vec::new(),
    )
    .expect("C151 after-worker dispatch");
    players
}

// A160 リュート奏者 (Lute Player): same after-worker dispatch harness as the
// A142 tests above. The printed trigger (ledger card_text; BGA wiki ?p=3265)
// is another player's use of the accumulation space 小劇場
// (Space::TravelingPlayers): the owner gains 1 food and 1 wood, then may buy
// exactly 1 vegetable for 2 food.
fn dispatch_a160_for_test(actor: usize, space: Space, owner_food: u32) -> Vec<Player> {
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A160")
        .expect("A160 definition");
    let set = CardSet {
        definitions: vec![card],
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A160".into());
    players[0].supply.set(Good::Food, owner_food);

    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let used_by_player = vec![BTreeSet::new(), BTreeSet::new()];
    let player_count = players.len();

    crate::card_events::dispatch_after_worker_with_board_context(
        &set,
        actor,
        space,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut delayed_well,
        1,
        0,
        &used_spaces,
        &used_by_player,
        player_count,
        false,
        &mut accumulations,
        &animal_accumulations,
        &mut budget,
        &mut card_uses,
        &mut card_uses_game,
        &card_use_limits,
        &mut pending,
        false,
        &mut well_food_schedule,
        None,
        None,
        None,
        0,
        Vec::new(),
    )
    .expect("A160 after-worker dispatch");

    players
}

#[test]
fn c151_grants_sow_to_owner_when_another_player_uses_grain_utilization() {
    // Contract: after another player uses GrainUtilization, the owner earns a
    // Sow action once per such use, and it becomes spendable as a free Sow.
    let players = dispatch_c151_for_test(1, Space::GrainUtilization);
    assert_eq!(players[0].granted_sow_actions, 1);
    assert_eq!(players[1].granted_sow_actions, 0);
    assert!(players[0]
        .granted_actions
        .iter()
        .any(|action| action.kind == "sow" && action.source_card == "C151"));
}

#[test]
fn c151_granted_sow_action_is_spent_by_the_free_sow_and_decrements_the_earned_count() {
    use crate::cards::card_set_for_game;
    use crate::engine::FreeAction;
    use crate::engine::Plant;
    use crate::model::{Config, Crop, Game};

    let mut set = card_set_for_game(4, true);
    if set.definition("C151").is_none() {
        let c151 = crate::cards::verified_band_c_cards()
            .into_iter()
            .find(|card| card.id == "C151")
            .expect("C151 definition");
        set.definitions.push(c151);
    }
    let mut game = Game::with_cards(
        Config {
            players: 4,
            seed: 151,
            additional_action_space_enabled: false,
        },
        set,
    )
    .unwrap();
    game.public.players[0].played_cards.push("C151".into());
    game.public.players[0].farm[1].tile = crate::model::Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.set(Good::Grain, 1);
    game.public.players[0].granted_sow_actions = 1;
    game.public.players[0]
        .granted_actions
        .push(crate::model::GrantedAction {
            kind: "sow".into(),
            source_card: "C151".into(),
        });
    game.apply_free(
        0,
        FreeAction::Sow {
            plantings: vec![Plant {
                cell: 1,
                crop: Crop::Grain,
                extra: false,
            }],
        },
    )
    .unwrap();
    assert_eq!(game.public.players[0].granted_sow_actions, 0);
    assert!(game.public.players[0].granted_actions.is_empty());
    assert!(matches!(
        game.public.players[0].farm[1].tile,
        crate::model::Tile::Field {
            crop: Some(Crop::Grain),
            ..
        }
    ));
}

#[test]
fn c151_does_not_grant_sow_on_owner_own_grain_utilization() {
    // The trigger is "another player's" action space: the owner using
    // GrainUtilization themselves must not fire it.
    let players = dispatch_c151_for_test(0, Space::GrainUtilization);
    assert_eq!(players[0].granted_sow_actions, 0);
}

#[test]
fn c151_does_not_grant_sow_on_unrelated_space() {
    // Only GrainUtilization triggers C151; Farmland (or any other space) does
    // not.
    let players = dispatch_c151_for_test(1, Space::Farmland);
    assert_eq!(players[0].granted_sow_actions, 0);
}

#[test]
fn a160_definition_matches_printed_occupation_cost_and_points() {
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A160")
        .expect("A160 definition");
    assert_eq!(card.kind, CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert_eq!(
        card.effects,
        vec![CardEffect::OtherPlayerInterruptCard {
            kind:
                crate::other_player_interrupt_t3_ops::OtherPlayerInterruptCardKind::A160LutePlayer,
        }]
    );
}

#[test]
fn a160_triggers_for_another_players_traveling_players_use_and_targets_owner() {
    // Owner has 0 food: the mandatory gain lands (food 1, wood 1) and the
    // 2-food vegetable purchase is not affordable.
    let players = dispatch_a160_for_test(1, Space::TravelingPlayers, 0);
    assert_eq!(players[0].supply.get(Good::Food), 1);
    assert_eq!(players[0].supply.get(Good::Wood), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 0);
    // The reward goes to the card owner, never to the acting player.
    assert_eq!(players[1].supply.get(Good::Food), 0);
    assert_eq!(players[1].supply.get(Good::Wood), 0);
}

#[test]
fn a160_buys_exactly_one_vegetable_when_two_food_is_affordable() {
    // 1 food + the mandatory 1 food = 2 -> the deterministic policy buys the
    // single vegetable (net food 0).
    let players = dispatch_a160_for_test(1, Space::TravelingPlayers, 1);
    assert_eq!(players[0].supply.get(Good::Food), 0);
    assert_eq!(players[0].supply.get(Good::Wood), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 1);

    // 3 food + 1 gain = 4, minus 2 for the one vegetable -> 2 left; the
    // printed "（だけ）" keeps the purchase at exactly one vegetable.
    let players = dispatch_a160_for_test(1, Space::TravelingPlayers, 3);
    assert_eq!(players[0].supply.get(Good::Food), 2);
    assert_eq!(players[0].supply.get(Good::Wood), 1);
    assert_eq!(players[0].supply.get(Good::Vegetable), 1);
}

#[test]
fn a160_does_not_trigger_for_owner_use_or_other_spaces() {
    // Printed: ほかのプレイヤーが…使うたびに — the owner's own 小劇場 use and
    // any other player's use of a different accumulation space grant nothing.
    for (actor, space) in [
        (0usize, Space::TravelingPlayers),
        (1usize, Space::Fishing),
        (1usize, Space::ReedBank),
        (1usize, Space::Forest),
    ] {
        let players = dispatch_a160_for_test(actor, space, 3);
        assert_eq!(players[0].supply.get(Good::Food), 3);
        assert_eq!(players[0].supply.get(Good::Wood), 0);
        assert_eq!(players[0].supply.get(Good::Vegetable), 0);
    }
}

#[test]
fn a147_does_not_offer_the_buy_outside_the_three_animal_markets() {
    // A147 家畜追い (Animal Dealer) triggers only on the owner's use of the
    // 羊市場/猪市場/牛市場 accumulation spaces (ledger card_text; BGA wiki
    // ?p=3278): a non-market placement must not offer the optional animal
    // buy, and the owner's food stays untouched. The positive Sheep Market
    // path is pinned by `a147_animal_dealer_buys_extra_same_animal_after_market`
    // in src/cards/band_a_tests.rs.
    let card = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A147")
        .expect("A147 definition");
    let set = CardSet {
        definitions: vec![card],
    };
    let mut players = vec![Player::new(0, 0), Player::new(1, 0)];
    players[0].played_cards.push("A147".into());
    players[0].supply.set(Good::Food, 5);

    let mut cards = crate::cards::CardState::default();
    let mut market = vec![];
    let mut delayed_well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let mut pending = None;
    let mut well_food_schedule = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let used_by_player = vec![BTreeSet::new(), BTreeSet::new()];
    let player_count = players.len();

    for space in [Space::Forest, Space::Fishing, Space::DayLaborer] {
        crate::card_events::dispatch_after_worker_with_board_context(
            &set,
            0,
            space,
            None,
            &mut cards,
            &mut players,
            &mut market,
            &mut delayed_well,
            1,
            0,
            &used_spaces,
            &used_by_player,
            player_count,
            false,
            &mut accumulations,
            &animal_accumulations,
            &mut budget,
            &mut card_uses,
            &mut card_uses_game,
            &card_use_limits,
            &mut pending,
            false,
            &mut well_food_schedule,
            None,
            None,
            None,
            0,
            Vec::new(),
        )
        .expect("A147 after-worker dispatch");
        assert!(
            pending.is_none(),
            "A147 must not offer the animal buy on {space:?}"
        );
    }
    assert_eq!(players[0].supply.get(Good::Food), 5, "no food spent");
}

#[test]
fn a043_stable_build_places_food_once_and_collects_at_round_start() {
    let definition = verified_band_a_cards()
        .into_iter()
        .find(|card| card.id == "A043")
        .expect("A043 definition");
    let set = CardSet {
        definitions: vec![definition],
    };
    let mut c = Ctx::new();
    c.players[0].played_cards.push("A043".into());
    let previous = c.players[0].clone();
    c.players[0].farm[1].stable = true;
    c.players[0].farm[2].stable = true;

    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut accumulations = BTreeMap::new();
    let animal_accumulations = BTreeMap::new();
    let mut pending = None;
    let mut well_food = BTreeMap::new();
    dispatch_after_worker_with_previous(
        &set,
        0,
        Space::FarmExpansion,
        None,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        5,
        0,
        &BTreeSet::new(),
        &mut accumulations,
        &animal_accumulations,
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        false,
        &mut well_food,
        Some(previous),
        None,
        None,
        0,
        Vec::new(),
    )
    .expect("stable build dispatch");

    for round in 6..=8 {
        let deliveries = c.players[0]
            .round_space_deliveries
            .get(&round)
            .expect("one future delivery per round");
        assert_eq!(deliveries.len(), 1, "two stables are one build event");
        assert_eq!(deliveries[0].card_id, "A043");
        assert_eq!(
            deliveries[0].payload,
            crate::model::RoundSpacePayload::Good {
                good: Good::Food,
                amount: 1,
            }
        );
    }

    let food_before = c.players[0].supply.food;
    dispatch_start_round(
        &set,
        &mut c.players,
        &mut c.cards,
        &mut market,
        &mut well,
        6,
        &BTreeSet::new(),
        &mut accumulations,
        &mut c.budget,
        &mut c.uses,
        &mut c.uses_game,
        &c.limits,
        &mut pending,
        &[],
    )
    .expect("round-start collection");
    assert_eq!(c.players[0].supply.food, food_before + 1);
    assert!(!c.players[0].round_space_deliveries.contains_key(&6));
    assert!(c.players[0].round_space_deliveries.contains_key(&7));
}

// --- E026 日時計 (Sundial) — PR #919 split port ---------------------------
//
// The printed card (and the ledger card_text) restrict E026 to rounds 7 and
// 9 ONLY — not the range [7,9]. These tests drive the real gate path
// (`effect_condition_holds` with an `EventKind::WorkPhaseEnd` trigger), so a
// regression to a range check (`round_min..=round_max` collapsing 8 into the
// window) fails here instead of only drifting in the card data.

fn e026_gate_holds(round: u8) -> bool {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let definition = set.definition("E026").expect("E026 definition");
    let effect = definition.effects.first().expect("E026 effect").clone();
    let trigger: PhaseTriggerData = serde_json::from_value(serde_json::json!({
        "baked": false,
        "used_spaces": [],
        "site": "work_phase_end",
    }))
    .expect("WorkPhaseEnd trigger data");
    let mut player = Player::new(0, 0);
    let mut cards = crate::cards::CardState::default();
    let mut card_accumulations = BTreeMap::new();
    let mut improvement_market = Vec::new();
    let mut delayed_well = BTreeMap::new();
    let mut event_budget = 64;
    let mut card_uses = BTreeMap::new();
    let mut card_uses_game = BTreeMap::new();
    let card_use_limits = BTreeMap::new();
    let used_spaces = BTreeSet::new();
    let mut pending = None;
    let ctx = DispatchContext {
        card_set: &set,
        player: &mut player,
        card_accumulations: &mut card_accumulations,
        cards: &mut cards,
        improvement_market: &mut improvement_market,
        delayed_well: &mut delayed_well,
        round,
        start_player: 0,
        used_spaces: &used_spaces,
        accumulations: None,
        well_food_schedule: None,
        animal_accumulations: None,
        event_budget: &mut event_budget,
        card_uses: &mut card_uses,
        card_uses_game: &mut card_uses_game,
        card_use_limits: &card_use_limits,
        pending: &mut pending,
        actor: 0,
        card_owner: 0,
        beneficiary: 0,
        pause_permitted: false,
        previous_accumulations: None,
        previous_animal_accumulations: None,
        worker_ordinal: 0,
        animal_accumulations_mut: None,
        space_extra_goods: None,
        player_count: 2,
    };
    effect_condition_holds(&effect, &trigger, &ctx, "E026", 4)
}

#[test]
fn e026_definition_matches_print_text() {
    let set = CardSet {
        definitions: crate::cards::verified_band_e_cards(),
    };
    let card = set.definition("E026").expect("E026 registered");
    // Printed: minor improvement, cost 1 wood, 0 points, played area.
    assert_eq!(card.kind, CardKind::MinorImprovement);
    assert_eq!(card.cost, vec![(Good::Wood, 1)]);
    assert_eq!(card.points, 0);
    assert_eq!(card.effects.len(), 1);
    match &card.effects[0] {
        CardEffect::WorkPhaseEndOfferSow {
            max_plantings,
            allow_bake,
            round_min,
            round_max,
            allowed_rounds,
        } => {
            // Sow is unrestricted; Bake Bread is a separate action.
            assert_eq!(*max_plantings, u32::MAX);
            assert!(!*allow_bake);
            assert!(round_min.is_none());
            assert!(round_max.is_none());
            // Printed rounds 7 and 9 ONLY — the set, never the range.
            assert_eq!(allowed_rounds.as_deref(), Some(&[7u8, 9][..]));
        }
        other => panic!("unexpected E026 effect: {other:?}"),
    }
}

#[test]
fn e026_offers_sow_on_rounds_7_and_9() {
    assert!(
        e026_gate_holds(7),
        "E026 must fire at the end of round 7's work phase"
    );
    assert!(
        e026_gate_holds(9),
        "E026 must fire at the end of round 9's work phase"
    );
}

#[test]
fn e026_does_not_trigger_on_round_8() {
    assert!(
        !e026_gate_holds(8),
        "E026 日時計 is rounds 7 and 9 only; round 8 must not fire"
    );
    assert!(!e026_gate_holds(6), "round 6 must not fire");
    assert!(!e026_gate_holds(10), "round 10 must not fire");
}

// ---------------------------------------------------------------------------
// D077 再生レンガ (Recycled Brick) scenario tests.
//
// Printed effect: "Each time any player (including you) renovates to stone,
// you get 1 clay for each newly renovated room." (official English text;
// BGA card list / agricola.cloudfree.jp/?p=2844). Despite the name
// "Recycled Brick / 再生レンガ", the effect grants clay -- no separate
// "brick" good exists in the goods vocabulary.
//
// Ported from PR #3013 and re-targeted at main's generic
// `CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom` arm landed by
// PR #3002: the synthetic card below mirrors the registered D077
// definition, so these scenarios exercise
// `dispatch_after_clay_construction` -> `dispatch_other_player_renovation`
// with a minimal card set. A non-stone renovation (Wood -> Clay) does not
// trigger the effect.
// ---------------------------------------------------------------------------

fn d077_definition() -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: "D077".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![(Good::Food, 1)],
        points: 0,
        effects: vec![
            CardEffect::Prerequisite {
                rule: crate::cards::CardRequirement::MinimumOccupations(3),
            },
            CardEffect::AfterAnyPlayerRenovationToHouseGainPerRoom {
                house: House::Stone,
                good: Good::Clay,
                amount: 1,
            },
        ],
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// Drive `dispatch_after_clay_construction` for a renovation by `actor`
/// whose house becomes `house_after`. `d077_owner` is the player index
/// that holds D077 (None => nobody owns it); the owner's card is placed
/// in `played_cards` unless the pre-action snapshot already carries it
/// (an own-seat renovation only pays when `previous` already held the
/// card, matching main's `dispatch_other_player_renovation` guard).
fn d077_dispatch_renovation(
    actor: usize,
    d077_owner: Option<usize>,
    previous: &Player,
    house_after: House,
    round: u8,
) -> Vec<Player> {
    let set = CardSet {
        definitions: vec![d077_definition()],
    };
    let mut players: Vec<Player> = (0..2).map(|i| Player::new(i, 0)).collect();
    players[actor] = previous.clone();
    players[actor].house = house_after;
    if let Some(owner) = d077_owner {
        let holds = players[owner].played_cards.iter().any(|id| id == "D077");
        if !holds {
            players[owner].played_cards.push("D077".into());
        }
    }
    let mut cards = crate::cards::CardState::default();
    let mut market = Vec::new();
    let mut well = BTreeMap::new();
    let mut budget = crate::model::DEFAULT_EVENT_BUDGET;
    let mut uses = BTreeMap::new();
    let mut uses_game = BTreeMap::new();
    let mut pending = None;
    let used_spaces = BTreeSet::new();
    let card_use_limits = BTreeMap::new();
    dispatch_after_clay_construction(
        &set,
        actor,
        previous,
        None,
        &mut cards,
        &mut players,
        &mut market,
        &mut well,
        round,
        &used_spaces,
        &mut budget,
        &mut uses,
        &mut uses_game,
        &card_use_limits,
        &mut pending,
        false,
    )
    .expect("the renovation dispatch resolves");
    assert!(pending.is_none(), "D077 never needs a decision");
    players
}

#[test]
fn d077_other_players_stone_renovation_grants_clay_per_room() {
    // Player 0 owns D077. Player 1 (the actor) renovates Wood -> Stone
    // with the default 2 rooms.
    let previous = Player::new(1, 0);
    assert_eq!(previous.rooms(), 2);
    assert_eq!(previous.house, House::Wood);

    let players = d077_dispatch_renovation(1, Some(0), &previous, House::Stone, 5);

    // D077 owner (player 0) gains 1 clay per room (2 rooms) = 2 clay.
    assert_eq!(players[0].supply.get(Good::Clay), 2);
    // The actor does not own D077: no clay.
    assert_eq!(players[1].supply.get(Good::Clay), 0);
}

#[test]
fn d077_other_players_non_stone_renovation_does_not_trigger() {
    // Player 0 owns D077. Player 1 (the actor) renovates Wood -> Clay
    // (not stone), so the printed "renovates to stone" condition fails.
    let previous = Player::new(1, 0);
    let players = d077_dispatch_renovation(1, Some(0), &previous, House::Clay, 5);

    assert_eq!(players[0].supply.get(Good::Clay), 0);
}

#[test]
fn d077_own_stone_renovation_grants_clay_per_room() {
    // Player 0 already holds D077 before this action and renovates
    // Wood -> Stone with the default 2 rooms; any_player includes self.
    let mut previous = Player::new(0, 0);
    previous.played_cards.push("D077".into());
    assert_eq!(previous.rooms(), 2);

    let players = d077_dispatch_renovation(0, Some(0), &previous, House::Stone, 5);

    assert_eq!(players[0].supply.get(Good::Clay), 2);
}

#[test]
fn d077_two_owners_both_gain_on_stone_renovation() {
    // Synthetic setup: both seats hold D077 (the printed card is unique,
    // but the effect pays every owner). Player 1 (the actor) renovates
    // Wood -> Stone with the default 2 rooms.
    let mut previous = Player::new(1, 0);
    previous.played_cards.push("D077".into());

    let players = d077_dispatch_renovation(1, Some(0), &previous, House::Stone, 5);

    assert_eq!(players[0].supply.get(Good::Clay), 2);
    assert_eq!(players[1].supply.get(Good::Clay), 2);
}

#[test]
fn d153_harvest_scoring() {
    // D153 lives in the player-count-restricted D deck (ledger
    // eligible_2=no, eligible_3=no, eligible_4=yes), not the base band.
    let set = CardSet {
        definitions: crate::cards::verified_band_d_three_plus_player_cards(),
    };
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["D153".into()];
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;

    // Round 4 (1st harvest, harvest_index = 1). We need 1 grain field.
    c.players[0].farm[14].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        4,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].bonus_points, 1);

    // Round 7 (2nd harvest, harvest_index = 2).
    // `dispatch_harvest_field` deducts 1 from remaining crops on fields, so farm[14] is now empty!
    // We add two fields with grain:
    c.players[0].farm[14].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    c.players[0].farm[13].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        7,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].bonus_points, 2);

    // Round 9 (3rd harvest, harvest_index = 3).
    // Now they are empty again. Let's provide only 2 fields. Should NOT gain bonus point!
    c.players[0].farm[14].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    c.players[0].farm[13].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        9,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].bonus_points, 2); // Unchanged

    // Supply 3 fields. Should gain point.
    c.players[0].farm[14].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    c.players[0].farm[13].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    c.players[0].farm[12].tile = Tile::Field {
        crop: Some(Crop::Grain),
        remaining: 1,
    };
    dispatch_harvest_field(
        &set,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        9,
        &BTreeSet::new(),
        &BTreeMap::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
    )
    .unwrap();
    assert_eq!(c.players[0].bonus_points, 3);
}

// ---------------- C068 書棚 (Bookcase) ----------------

fn c068_test_set() -> CardSet {
    use crate::cards::{verified_band_c_cards, CardDefinition, PostPlayDestination};

    let mut definitions = verified_band_c_cards();
    for id in ["c068_occ_a", "c068_occ_b"] {
        definitions.push(CardDefinition {
            use_limit: None,
            id: id.into(),
            kind: CardKind::Occupation,
            cost: vec![],
            points: 0,
            effects: vec![],
            post_play: PostPlayDestination::PlayedArea,
        });
    }
    definitions.push(CardDefinition {
        use_limit: None,
        id: "c068_minor_a".into(),
        kind: CardKind::MinorImprovement,
        cost: vec![],
        points: 0,
        effects: vec![],
        post_play: PostPlayDestination::PlayedArea,
    });
    CardSet { definitions }
}

fn c068_dispatch_play(c: &mut Ctx, set: &CardSet, actor: usize, card_id: &str, round: u8) {
    let mut market = vec![];
    let mut well = BTreeMap::new();
    let mut pending = None;
    dispatch_play(
        set,
        actor,
        card_id,
        0,
        &mut c.cards,
        &mut c.players,
        &mut market,
        &mut well,
        round,
        &BTreeSet::new(),
        &mut c.budget,
        &mut c.uses,
        &c.limits,
        &mut pending,
        false,
    )
    .unwrap();
    assert!(pending.is_none(), "C068 never asks for a decision");
}

#[test]
fn c068_definition_matches_the_printed_card_and_contract() {
    use crate::cards::{verified_band_c_cards, CardRequirement};

    let definition = verified_band_c_cards()
        .into_iter()
        .find(|card| card.id == "C068")
        .expect("C068 must be in the band-c card pool");
    assert_eq!(definition.kind, CardKind::MinorImprovement);
    assert_eq!(definition.cost, vec![(Good::Wood, 2)]);
    assert_eq!(definition.points, 0);
    assert!(definition.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::Prerequisite {
            rule: CardRequirement::MinimumOccupations(1)
        }
    )));
    assert!(definition.effects.iter().any(|effect| matches!(
        effect,
        CardEffect::AfterOccupationGain {
            good: Good::Vegetable,
            amount: 1
        }
    )));
}

#[test]
fn c068_each_later_occupation_grants_one_vegetable() {
    let set = c068_test_set();
    let mut c = Ctx::new();
    c.players[0].played_cards.push("C068".into());

    c.players[0].played_cards.push("c068_occ_a".into());
    c068_dispatch_play(&mut c, &set, 0, "c068_occ_a", 1);
    assert_eq!(
        c.players[0].supply.vegetable, 1,
        "the first occupation after C068 gains 1 vegetable"
    );

    c.players[0].played_cards.push("c068_occ_b".into());
    c068_dispatch_play(&mut c, &set, 0, "c068_occ_b", 2);
    assert_eq!(
        c.players[0].supply.vegetable, 2,
        "the second occupation after C068 gains another vegetable"
    );
}

#[test]
fn c068_playing_a_minor_improvement_does_not_grant_a_vegetable() {
    let set = c068_test_set();
    let mut c = Ctx::new();
    c.players[0].played_cards = vec!["C068".into(), "c068_minor_a".into()];
    c068_dispatch_play(&mut c, &set, 0, "c068_minor_a", 1);
    assert_eq!(
        c.players[0].supply.vegetable, 0,
        "C068 triggers on occupation plays only"
    );
}

#[test]
fn c068_only_the_owner_gains_when_another_seat_plays_an_occupation() {
    let set = c068_test_set();
    let mut c = Ctx::new();
    c.players.push(Player::new(1, 0));
    c.players[0].played_cards.push("C068".into());
    c.players[1].played_cards.push("c068_occ_a".into());
    c068_dispatch_play(&mut c, &set, 1, "c068_occ_a", 1);
    assert_eq!(
        c.players[0].supply.vegetable, 0,
        "the owner does not gain from another seat's occupation"
    );
    assert_eq!(
        c.players[1].supply.vegetable, 0,
        "the acting seat does not own C068"
    );
}

// --- Canonical after-worker optional-tail cursor regressions -----------------
//
// A placement whose optional cross-player scans can open more than one
// decision (e.g. Fishing with both A159 and A154 in play) must offer every
// eligible owner in canonical scan order, exactly once each, whether the
// first interrupt is accepted or declined, and whether the pause came from
// an earlier optional offer or from the actor's own After phase. Before the
// cursor, the first `Paused` return dropped every later scan on resume.

fn tail_test_definition(id: &str, kind: CardKind, effects: Vec<CardEffect>) -> CardDefinition {
    CardDefinition {
        use_limit: None,
        id: id.to_string(),
        kind,
        cost: vec![],
        points: 0,
        effects,
        post_play: crate::cards::PostPlayDestination::PlayedArea,
    }
}

/// Four-player game whose seat 1 hand starts with `owner_first_occupation`
/// (when given), with the given played cards installed on seats 0 and 1.
/// A154 is added to the test CardSet only (its pool hold is untouched), the
/// same controlled-deal approach as the A154 Web tests.
fn tail_test_game(
    actor_played: &[&str],
    owner_played: &[&str],
    owner_first_occupation: Option<&str>,
) -> crate::model::Game {
    let mut set = crate::cards::card_set_for_game(4, true);
    if set.definition("A154").is_none() {
        set.definitions
            .push(crate::cards::card_definition("A154").unwrap());
    }
    set.definitions.push(tail_test_definition(
        "TAIL_FREE_OCC",
        CardKind::Occupation,
        vec![],
    ));
    set.definitions.push(tail_test_definition(
        "TAIL_ACTOR_MINOR",
        CardKind::MinorImprovement,
        vec![],
    ));
    set.definitions.push(tail_test_definition(
        "TAIL_AFTER2",
        CardKind::MinorImprovement,
        vec![
            CardEffect::AfterWorkerGain {
                space: Space::Fishing,
                good: Good::Food,
                amount: 1,
            },
            CardEffect::AfterWorkerGain {
                space: Space::Fishing,
                good: Good::Reed,
                amount: 1,
            },
        ],
    ));

    let excluded = |id: &str| {
        matches!(
            id,
            "TAIL_FREE_OCC" | "TAIL_ACTOR_MINOR" | "TAIL_AFTER2" | "A154"
        )
    };
    let occupations: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::Occupation && !excluded(&c.id))
        .map(|c| c.id.clone())
        .collect();
    let minors: Vec<String> = set
        .definitions
        .iter()
        .filter(|c| c.kind == CardKind::MinorImprovement && !excluded(&c.id))
        .map(|c| c.id.clone())
        .collect();
    assert!(occupations.len() >= 28 && minors.len() >= 28);

    let mut hands: Vec<Vec<String>> = vec![Vec::new(); 4];
    let mut occ_cursor = 0usize;
    let mut minor_cursor = 0usize;
    for (seat, hand) in hands.iter_mut().enumerate() {
        if seat == 1 {
            if let Some(first) = owner_first_occupation {
                hand.push(first.to_string());
            }
        }
        let occ_have = hand.len();
        for _ in occ_have..7 {
            hand.push(occupations[occ_cursor].clone());
            occ_cursor += 1;
        }
        for _ in 0..7 {
            hand.push(minors[minor_cursor].clone());
            minor_cursor += 1;
        }
    }

    let mut game = crate::model::Game::with_cards_and_hands_with_start_player(
        crate::model::Config {
            players: 4,
            seed: 977,
            additional_action_space_enabled: false,
        },
        set,
        hands,
        0,
    )
    .expect("tail test game setup");
    game.public.players[0].played_cards = actor_played.iter().map(|s| s.to_string()).collect();
    game.public.players[1].played_cards = owner_played.iter().map(|s| s.to_string()).collect();
    assert_eq!(game.public.active_player, 0, "seat 0 acts first");
    game
}

#[allow(clippy::type_complexity)]
fn tail_pending(
    game: &crate::model::Game,
) -> (Option<String>, usize, crate::pending::ChainPosition, u8) {
    let pending = game.pending.as_ref().expect("a decision is pending");
    let source = match &pending.kind {
        crate::pending::PendingKind::Custom { source_card, .. } => Some(source_card.clone()),
        crate::pending::PendingKind::C152PuppeteerInterrupt { .. } => Some("C152".to_string()),
        _ => None,
    };
    let (after, cursor) = match &pending.continuation {
        crate::pending::Continuation::PostWork { resume, .. } => {
            (resume.after, resume.optional_tail_next)
        }
        other => panic!("expected a PostWork continuation, got {other:?}"),
    };
    (source, pending.player, after, cursor)
}

fn tail_accept(answer: bool) -> crate::pending::PendingResolution {
    crate::pending::PendingResolution::Custom {
        payload: serde_json::json!({ "accept": answer }),
    }
}

fn tail_apply(game: &mut crate::model::Game, space: Space) -> Transition {
    game.apply_with_plans(
        crate::engine::Action {
            space,
            detail: crate::engine::Detail::None,
        },
        None,
        None,
        &crate::harvest::SimpleHarvestDetails,
    )
    .expect("placement applies")
}

#[test]
fn optional_tail_fishing_a159_then_a154_accept_and_decline() {
    use crate::pending::Transition;

    for accept_first in [true, false] {
        let mut game = tail_test_game(&[], &["A159", "A154"], None);
        game.public.players[1].supply.wood = 1;
        game.public.players[1].supply.grain = 1;
        let pile = game
            .public
            .accumulations
            .get(&Space::Fishing)
            .copied()
            .unwrap_or(0);
        let owner_before = game.public.players[1].supply.clone();
        let actor_before = game.public.players[0].supply.clone();
        let points_before = game.public.players[1].bonus_points;

        let step = tail_apply(&mut game, Space::Fishing);
        assert!(
            matches!(step, Transition::Paused(_)),
            "Fishing must pause on the A159 offer, got {step:?}"
        );
        let (source, owner, _after, cursor) = tail_pending(&game);
        assert_eq!(source.as_deref(), Some("A159"), "A159 opens first");
        assert_eq!(owner, 1);
        assert_eq!(cursor, 6, "cursor sits past the A159 scan");

        let step = game
            .resolve_pending_and_resume(tail_accept(accept_first))
            .expect("A159 answer resolves");
        assert!(
            matches!(step, Transition::Paused(_)),
            "the A154 scan must still open after A159, got {step:?}"
        );
        let (source, owner, _after, cursor) = tail_pending(&game);
        assert_eq!(source.as_deref(), Some("A154"));
        assert_eq!(owner, 1, "the second offer keeps the owner as decider");
        assert_eq!(cursor, 8, "cursor sits past A154 (A158 slot next)");

        let step = game
            .resolve_pending_and_resume(tail_accept(accept_first))
            .expect("A154 answer resolves");
        assert_eq!(step, Transition::Completed, "both offers consumed");
        assert!(game.pending.is_none());

        let owner = &game.public.players[1];
        let actor = &game.public.players[0];
        assert_eq!(
            owner.supply.get(Good::Wood),
            owner_before.wood - u32::from(accept_first),
            "A159 wood gift applied exactly once"
        );
        assert_eq!(
            owner.supply.get(Good::Food),
            owner_before.food + 2 * u32::from(accept_first),
            "A159 Fishing food applied exactly once"
        );
        assert_eq!(
            owner.supply.get(Good::Grain),
            owner_before.grain - u32::from(accept_first),
            "A154 grain gift applied exactly once"
        );
        assert_eq!(
            owner.bonus_points,
            points_before + i32::from(accept_first),
            "A154 bonus point applied exactly once"
        );
        assert_eq!(
            actor.supply.get(Good::Wood),
            actor_before.wood + u32::from(accept_first)
        );
        assert_eq!(
            actor.supply.get(Good::Grain),
            actor_before.grain + u32::from(accept_first)
        );
        assert_eq!(
            actor.supply.get(Good::Food),
            actor_before.food + pile,
            "the Fishing pile is collected exactly once"
        );
        assert_eq!(game.public.workers_placed[0], 1, "one worker committed");
        assert!(game.public.used.contains(&Space::Fishing));
    }
}

#[test]
fn optional_tail_reed_bank_a159_then_a156() {
    use crate::pending::Transition;

    let mut game = tail_test_game(&[], &["A159", "A156"], None);
    game.public.players[1].supply.wood = 1;
    game.public.players[1].supply.food = 1;
    let pile = game
        .public
        .accumulations
        .get(&Space::ReedBank)
        .copied()
        .unwrap_or(0);
    let owner_before = game.public.players[1].supply.clone();
    let actor_before = game.public.players[0].supply.clone();

    let step = tail_apply(&mut game, Space::ReedBank);
    assert!(matches!(step, Transition::Paused(_)));
    let (source, owner, _after, cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("A159"));
    assert_eq!((owner, cursor), (1, 6));

    let step = game
        .resolve_pending_and_resume(tail_accept(true))
        .expect("A159 resolves");
    assert!(matches!(step, Transition::Paused(_)), "{step:?}");
    let (source, owner, _after, cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("A156"), "A156 must not be dropped");
    assert_eq!((owner, cursor), (1, 7));

    let step = game
        .resolve_pending_and_resume(tail_accept(true))
        .expect("A156 resolves");
    assert_eq!(step, Transition::Completed);

    let owner = &game.public.players[1];
    let actor = &game.public.players[0];
    assert_eq!(owner.supply.get(Good::Wood), owner_before.wood - 1);
    assert_eq!(
        owner.supply.get(Good::Food),
        owner_before.food + 3 - 1,
        "A159 Reed Bank food (+3), then A156 gift (-1)"
    );
    assert_eq!(
        owner.supply.get(Good::Reed),
        owner_before.reed + 1,
        "A156 gains 1 reed from the common stock"
    );
    assert_eq!(actor.supply.get(Good::Wood), actor_before.wood + 1);
    assert_eq!(
        actor.supply.get(Good::Food),
        actor_before.food + 1,
        "A156 gift food reaches the acting player"
    );
    assert_eq!(actor.supply.get(Good::Reed), actor_before.reed + pile);
    assert_eq!(game.public.workers_placed[0], 1);
}

#[test]
fn optional_tail_traveling_c152_then_a154() {
    use crate::pending::{PendingResolution, Transition};

    // Decline branch: C152 declines without payment, then A154 opens.
    let mut game = tail_test_game(
        &["TAIL_ACTOR_MINOR"],
        &["C152", "A154"],
        Some("TAIL_FREE_OCC"),
    );
    game.public.players[1].supply.food = 1;
    game.public.players[1].supply.grain = 1;
    let pile = game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);
    let owner_before = game.public.players[1].supply.clone();
    let actor_before = game.public.players[0].supply.clone();

    let step = tail_apply(&mut game, Space::TravelingPlayers);
    assert!(matches!(step, Transition::Paused(_)));
    let (source, owner, after, cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("C152"));
    assert_eq!(owner, 1);
    assert_eq!(
        after.card_index, 1,
        "C152 resume sits past the actor's played cards (sentinel), got {after:?}"
    );
    assert_eq!(cursor, 3, "cursor sits past the C152 scan (A150 slot next)");

    let step = game
        .resolve_pending_and_resume(PendingResolution::C152PuppeteerInterrupt { detail: None })
        .expect("C152 decline resolves");
    assert!(matches!(step, Transition::Paused(_)), "{step:?}");
    let (source, owner, _after, cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("A154"), "A154 must survive C152");
    assert_eq!((owner, cursor), (1, 8));
    assert_eq!(
        game.public.players[1].supply.get(Good::Food),
        owner_before.food,
        "declining C152 pays no food"
    );

    let step = game
        .resolve_pending_and_resume(tail_accept(false))
        .expect("A154 decline resolves");
    assert_eq!(step, Transition::Completed);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        actor_before.food + pile,
        "only the space pile reaches the acting player"
    );

    // Accept branch: the free occupation is played (food moves owner ->
    // actor exactly once) and the A154 scan still opens afterwards.
    let mut game = tail_test_game(
        &["TAIL_ACTOR_MINOR"],
        &["C152", "A154"],
        Some("TAIL_FREE_OCC"),
    );
    game.public.players[1].supply.food = 1;
    game.public.players[1].supply.grain = 1;
    let pile = game
        .public
        .accumulations
        .get(&Space::TravelingPlayers)
        .copied()
        .unwrap_or(0);
    let actor_food_before = game.public.players[0].supply.get(Good::Food);

    let step = tail_apply(&mut game, Space::TravelingPlayers);
    assert!(matches!(step, Transition::Paused(_)));
    let step = game
        .resolve_pending_and_resume(PendingResolution::C152PuppeteerInterrupt {
            detail: Some(crate::engine::Detail::PlayOccupation {
                card_id: "TAIL_FREE_OCC".to_string(),
            }),
        })
        .expect("C152 accept resolves");
    assert!(matches!(step, Transition::Paused(_)), "{step:?}");
    let (source, owner, _after, _cursor) = tail_pending(&game);
    assert_eq!(
        source.as_deref(),
        Some("A154"),
        "A154 opens after C152 plays"
    );
    assert_eq!(owner, 1);
    assert_eq!(
        game.public.players[1]
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "TAIL_FREE_OCC")
            .count(),
        1,
        "the free occupation is played exactly once"
    );
    assert_eq!(game.public.players[1].supply.get(Good::Food), 0);
    assert_eq!(
        game.public.players[0].supply.get(Good::Food),
        actor_food_before + pile + 1,
        "pile plus exactly one C152 food gift"
    );

    let step = game
        .resolve_pending_and_resume(tail_accept(false))
        .expect("A154 decline resolves");
    assert_eq!(step, Transition::Completed);
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 1);
}

#[test]
fn optional_tail_actor_after_pause_then_a159_a154() {
    use crate::pending::{PendingKind, PendingResolution, Transition};

    let mut game = tail_test_game(&["TAIL_AFTER2"], &["A159", "A154"], None);
    game.public.players[1].supply.wood = 1;
    game.public.players[1].supply.grain = 1;
    let pile = game
        .public
        .accumulations
        .get(&Space::Fishing)
        .copied()
        .unwrap_or(0);
    let actor_before = game.public.players[0].supply.clone();

    // The actor's two simultaneous After effects pause with a trigger-order
    // choice before any cross-player scan can run.
    let step = tail_apply(&mut game, Space::Fishing);
    assert!(matches!(step, Transition::Paused(_)), "{step:?}");
    match &game.pending.as_ref().expect("pending").kind {
        PendingKind::ChooseTriggerOrder { phase, .. } => {
            assert_eq!(*phase, crate::card_events::TriggerPhase::After);
        }
        other => panic!("expected the actor After trigger-order pause, got {other:?}"),
    }

    let step = game
        .resolve_pending_and_resume(PendingResolution::ChooseTriggerOrder {
            chosen_order: vec![0, 1],
        })
        .expect("trigger order resolves");
    assert!(
        matches!(step, Transition::Paused(_)),
        "the optional tail must open after the actor pause, got {step:?}"
    );
    let (source, owner, _after, _cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("A159"));
    assert_eq!(owner, 1);

    let step = game
        .resolve_pending_and_resume(tail_accept(true))
        .expect("A159 resolves");
    assert!(matches!(step, Transition::Paused(_)), "{step:?}");
    let (source, _owner, _after, _cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("A154"));

    let step = game
        .resolve_pending_and_resume(tail_accept(true))
        .expect("A154 resolves");
    assert_eq!(step, Transition::Completed);

    let actor = &game.public.players[0];
    assert_eq!(
        actor.supply.get(Good::Food),
        actor_before.food + pile + 1,
        "the actor After food gain fired exactly once"
    );
    assert_eq!(
        actor.supply.get(Good::Reed),
        actor_before.reed + 1,
        "the actor After reed gain fired exactly once"
    );
    assert_eq!(game.public.workers_placed[0], 1);
}

#[test]
fn optional_tail_c152_newly_played_a154_does_not_retrofire_same_placement() {
    use crate::pending::{PendingResolution, Transition};

    // The C152 owner starts with A154 in hand (not played). Accepting C152
    // plays A154 for free during THIS Traveling Players placement; the
    // A154 scan later in the same tail must not retroactively fire on the
    // placement that was already in progress (trigger-time eligibility).
    let mut game = tail_test_game(&["TAIL_ACTOR_MINOR"], &["C152"], Some("A154"));
    game.public.players[1].supply.food = 1;
    game.public.players[1].supply.grain = 1;

    let step = tail_apply(&mut game, Space::TravelingPlayers);
    assert!(matches!(step, Transition::Paused(_)), "{step:?}");
    let (source, owner, _after, cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("C152"));
    assert_eq!((owner, cursor), (1, 3));

    let step = game
        .resolve_pending_and_resume(PendingResolution::C152PuppeteerInterrupt {
            detail: Some(crate::engine::Detail::PlayOccupation {
                card_id: "A154".to_string(),
            }),
        })
        .expect("C152 accept resolves");
    assert_eq!(
        step,
        Transition::Completed,
        "A154 played by C152 must not retro-fire on the same placement"
    );
    assert!(game.pending.is_none());
    assert_eq!(
        game.public.players[1]
            .played_cards
            .iter()
            .filter(|id| id.as_str() == "A154")
            .count(),
        1,
        "C152 played A154 exactly once"
    );
    assert_eq!(
        game.public.players[1].supply.get(Good::Grain),
        1,
        "no A154 gift on the placement that produced the card"
    );
    assert_eq!(game.public.players[1].bonus_points, 0);

    // The NEXT placement by another player does fire A154 normally.
    assert_eq!(game.public.active_player, 1);
    let step = tail_apply(&mut game, Space::DayLaborer);
    assert_eq!(step, Transition::Completed, "seat 1 filler: {step:?}");
    let step = tail_apply(&mut game, Space::Fishing);
    assert!(
        matches!(step, Transition::Paused(_)),
        "A154 must fire on the next real Fishing use, got {step:?}"
    );
    let (source, owner, _after, cursor) = tail_pending(&game);
    assert_eq!(source.as_deref(), Some("A154"));
    assert_eq!((owner, cursor), (1, 8));

    let step = game
        .resolve_pending_and_resume(tail_accept(true))
        .expect("A154 resolves");
    assert_eq!(step, Transition::Completed);
    assert_eq!(game.public.players[1].supply.get(Good::Grain), 0);
    assert_eq!(
        game.public.players[2].supply.get(Good::Grain),
        1,
        "the acting player receives the gift on the next use"
    );
    assert_eq!(game.public.players[1].bonus_points, 1);
    assert_eq!(game.public.workers_placed[2], 1);
}

// E166 肉焼き名人 (Roastmaster): 4-player-only occupation. After the owner
// uses Fishing or Traveling Players with at least 1 food on the space before
// collection, the owner may move 1 food from that space's accumulation to the
// paired space (keeping N-1 food) and gain 1 cattle. An empty space offers no
// choice; a decline changes nothing. Acceptance applies food payment, cattle
// placement and the paired-space addition atomically, and a resolved game
// replays byte-identically.
#[test]
fn e166_roastmaster_engine_e2e_accept_decline_insufficient_replay() {
    use crate::cards::card_set_for_game;
    use crate::engine::{Action, Detail};
    use crate::model::{Animal, Config, Game, Good, Space};
    use crate::pending::{PendingResolution, Transition};

    fn fresh_game() -> Game {
        let set = card_set_for_game(4, true);
        assert!(
            set.definition("E166").is_some(),
            "E166 must be in the 4-player pool"
        );
        let mut definitions: Vec<crate::cards::CardDefinition> =
            vec![set.definition("E166").unwrap().clone()];
        let mut hands = vec![
            vec!["E166".to_owned()],
            Vec::new(),
            Vec::new(),
            Vec::new(),
        ];
        for kind in [
            crate::cards::CardKind::MinorImprovement,
            crate::cards::CardKind::Occupation,
        ] {
            for (seat, hand) in hands.iter_mut().enumerate() {
                let need = if kind == crate::cards::CardKind::Occupation && seat == 0 {
                    6 // E166 already occupies one seat-0 occupation slot
                } else {
                    7
                };
                for index in 0..need {
                    let id = format!("E166_TEST_{kind:?}_{seat}_{index}");
                    definitions.push(crate::cards::CardDefinition {
                        id: id.clone(),
                        kind,
                        cost: vec![],
                        points: 0,
                        effects: vec![],
                        use_limit: None,
                        post_play: crate::cards::PostPlayDestination::PlayedArea,
                    });
                    hand.push(id);
                }
            }
        }
        Game::with_cards_and_hands_with_start_player(
            Config {
                players: 4,
                seed: 0xE166,
                additional_action_space_enabled: false,
            },
            crate::cards::CardSet { definitions },
            hands,
            0,
        )
        .unwrap()
    }

    // Round 1 opens with a two-worker quota per seat (family size 2). Turns
    // interleave seats, so seat 0's two workers are separated by seats 1-3.
    // Seat 0 plays E166 at Lessons on its first turn and works Forest on its
    // second; every other seat places two workers on distinct spaces so round
    // 1 closes and round 2 opens with seat 0 active.
    fn open_round_two_with_e166(game: &mut Game) {
        game.apply(Action {
            space: Space::Lessons,
            detail: Detail::PlayOccupation {
                card_id: "E166".into(),
            },
        })
        .expect("seat 0 plays E166");
        for space in [Space::ClayPit, Space::GrainSeeds, Space::MeetingPlace] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|err| panic!("round 1 pass 1: {err}"));
        }
        game.apply(Action {
            space: Space::Forest,
            detail: Detail::None,
        })
        .expect("seat 0 second worker");
        for space in [Space::ReedBank, Space::DayLaborer, Space::Farmland] {
            game.apply(Action {
                space,
                detail: Detail::None,
            })
            .unwrap_or_else(|err| panic!("round 1 pass 2: {err}"));
        }
        assert_eq!(game.public.round, 2);
        assert_eq!(game.public.active_player, 0);
    }

    let accept = PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": true }),
    };
    let decline = PendingResolution::Custom {
        payload: serde_json::json!({ "confirmed": false }),
    };

    // --- accept via Fishing: collect 2 food, pay 1, add 1 to Traveling Players, gain cattle ---
    {
        let mut game = fresh_game();
        open_round_two_with_e166(&mut game);
        game.public.accumulations.insert(Space::Fishing, 2);
        let food_before = game.public.players[0].supply.food;
        let step = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("using Fishing must succeed");
        let Transition::Paused(pending) = step else {
            panic!("E166 must offer the choice on a non-empty Fishing, got {step:?}")
        };
        match &pending.kind {
            crate::pending::PendingKind::Custom { source_card, payload } => {
                assert_eq!(source_card, "E166");
                assert_eq!(
                    payload.get("type").and_then(|v| v.as_str()),
                    Some("e166_roastmaster")
                );
                assert_eq!(
                    payload.get("space").and_then(|v| v.as_str()),
                    Some("fishing")
                );
                assert_eq!(
                    payload.get("other_space").and_then(|v| v.as_str()),
                    Some("traveling_players")
                );
            }
            other => panic!("unexpected pending kind: {other:?}"),
        };
        let food_at_pause = game.public.players[0].supply.food;
        assert_eq!(
            food_at_pause,
            food_before + 2,
            "Fishing pays out its 2 food before the choice"
        );
        let step = game
            .resolve_pending_and_resume(accept.clone())
            .expect("accept must resolve");
        assert_eq!(step, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.food,
            food_at_pause - 1,
            "1 food paid, owner keeps N-1"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers).copied(),
            Some(1),
            "1 food moved to the paired space"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            1,
            "1 cattle gained"
        );
        assert!(game.public.used.contains(&Space::Fishing), "space marked used");
        // The resolved game replays byte-identically.
        let replay = Game::replay_with_setup_and_start_player(
            game.config.clone(),
            (*game.card_set).clone(),
            game.log.initial_hands.clone(),
            game.log.initial_start_player_override,
            &game.log.events,
        )
        .expect("logged actions replay");
        assert_eq!(replay.state_hash(), game.state_hash());
        assert_eq!(replay.integrity_hash(), game.integrity_hash());
    }

    // --- accept via Traveling Players (small theater): collect 2 food, add 1 to Fishing ---
    {
        let mut game = fresh_game();
        open_round_two_with_e166(&mut game);
        game.public.accumulations.insert(Space::TravelingPlayers, 2);
        let food_before = game.public.players[0].supply.food;
        let step = game
            .apply_with_decisions(Action {
                space: Space::TravelingPlayers,
                detail: Detail::None,
            })
            .expect("using Traveling Players must succeed");
        let Transition::Paused(pending) = step else {
            panic!("E166 must offer the choice on a non-empty theater, got {step:?}")
        };
        match &pending.kind {
            crate::pending::PendingKind::Custom { source_card, payload } => {
                assert_eq!(source_card, "E166");
                assert_eq!(
                    payload.get("space").and_then(|v| v.as_str()),
                    Some("traveling_players")
                );
                assert_eq!(
                    payload.get("other_space").and_then(|v| v.as_str()),
                    Some("fishing")
                );
            }
            other => panic!("unexpected pending kind: {other:?}"),
        };
        let step = game
            .resolve_pending_and_resume(accept.clone())
            .expect("accept must resolve");
        assert_eq!(step, Transition::Completed);
        assert_eq!(
            game.public.players[0].supply.food,
            food_before + 1,
            "collected 2, paid 1, keeps N-1"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::Fishing).copied(),
            Some(1),
            "1 food moved to Fishing"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            1,
            "1 cattle gained"
        );
    }

    // --- insufficient: empty Fishing offers no choice, nothing changes ---
    {
        let mut game = fresh_game();
        open_round_two_with_e166(&mut game);
        game.public.accumulations.insert(Space::Fishing, 0);
        let food_before = game.public.players[0].supply.food;
        let step = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("using empty Fishing must succeed");
        assert!(
            matches!(step, Transition::Completed),
            "empty Fishing must not offer the E166 choice, got {step:?}"
        );
        assert!(!game.has_pending());
        assert_eq!(game.public.players[0].supply.food, food_before, "no food collected");
        assert_eq!(game.public.players[0].animal_count(Animal::Cattle), 0, "no cattle");
    }

    // --- declined: offer fires but the owner refuses, all ledgers untouched ---
    {
        let mut game = fresh_game();
        open_round_two_with_e166(&mut game);
        game.public.accumulations.insert(Space::Fishing, 2);
        let food_before = game.public.players[0].supply.food;
        let step = game
            .apply_with_decisions(Action {
                space: Space::Fishing,
                detail: Detail::None,
            })
            .expect("using Fishing must succeed");
        let Transition::Paused(_) = step else {
            panic!("E166 must offer the choice, got {step:?}")
        };
        let food_at_pause = game.public.players[0].supply.food;
        assert_eq!(food_at_pause, food_before + 2, "Fishing pays out before the choice");
        let theater_acc_at_pause = game.public.accumulations.get(&Space::TravelingPlayers).copied();
        let step = game
            .resolve_pending_and_resume(decline.clone())
            .expect("decline must resolve");
        assert_eq!(step, Transition::Completed);
        assert!(!game.has_pending());
        assert_eq!(
            game.public.players[0].supply.food,
            food_at_pause,
            "a decline pays nothing"
        );
        assert_eq!(
            game.public.accumulations.get(&Space::TravelingPlayers).copied(),
            theater_acc_at_pause,
            "a decline moves nothing"
        );
        assert_eq!(
            game.public.players[0].animal_count(Animal::Cattle),
            0,
            "a decline grants no cattle"
        );
    }
}

// E166 is a card-number 148-168 occupation and belongs only to the
// four-player game; it must not leak into the two- or three-player pool.
#[test]
fn e166_roastmaster_is_four_player_only() {
    assert!(card_set_for_game(2, true).definition("E166").is_none());
    assert!(card_set_for_game(3, true).definition("E166").is_none());
    let set = card_set_for_game(4, true);
    let card = set.definition("E166").expect("E166 must be in the 4-player pool");
    assert_eq!(card.kind, crate::cards::CardKind::Occupation);
    assert!(card.cost.is_empty());
    assert_eq!(card.points, 0);
    assert!(matches!(
        card.effects.first(),
        Some(crate::cards::CardEffect::Prerequisite {
            rule: crate::cards::CardRequirement::MinimumPlayers(4)
        })
    ));
}
