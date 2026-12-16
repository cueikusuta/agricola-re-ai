//! Implementation tests for the end-of-work-phase trigger chapter
//! (t_7b45f356): B140 農場労働者 / B158 森林地区管理 / D130 日曜大工 /
//! D142 じゃがいも植え / E020 鉄のくわ / E023 養蜂場 / E026 日時計 /
//! E087 改築名人 / E143 炭鉱夫 / E158 石材保管人.
//!
//! The contract layer (tests/ch07_work_phase_end_trigger_contracts.rs, a
//! frozen Phase 2 artifact) pins the spec/test side; this file pins the
//! ENGINE side: the dedicated chapter pass inside
//! `card_events::dispatch_work_phase_end`, the per-round offer ledger, the
//! pause/resume queue in seat order, and the harvest-round ordering.
//!
//! Engine-path tests drive the real production paths (`Game::apply` →
//! `next_worker_or_round` → the chapter pass → `resolve_pending_and_resume`).
//! The offer tests place through `apply_with_decisions`: the one-shot
//! `apply` commits the printed "may" with its default decline (PR #392
//! headless contract), which is exactly the decline half of each contract.

use agricola_re_ai::cards::{card_set_for_game, update_card_points_on_play};
use agricola_re_ai::engine::{Action, Detail, Plant};
use agricola_re_ai::model::{Config, Crop, Game, Good, House, RoundCard, Space, Tile};
use agricola_re_ai::pending::PendingResolution;

/// A real card instance move into `player`'s played area (b_ch01 pattern).
fn move_card_to_played_area(game: &mut Game, player: usize, card_id: &str) {
    let mut removed = false;
    for hand in &mut game.cards.hands {
        if let Some(pos) = hand.iter().position(|id| id == card_id) {
            hand.remove(pos);
            removed = true;
            break;
        }
    }
    if !removed {
        if let Some(pos) = game.cards.undealt.iter().position(|id| id == card_id) {
            game.cards.undealt.remove(pos);
            removed = true;
        }
    }
    assert!(removed, "{card_id} must exist in the card state");
    game.public.players[player]
        .played_cards
        .push(card_id.to_string());
    let points = game
        .card_set
        .definition(card_id)
        .map(|card| card.points)
        .unwrap_or(0);
    update_card_points_on_play(&mut game.public.players[player], points)
        .expect("card points update");
}

/// Build a game from the experimental pool, hand `owner` the card, and pin
/// the round-1 placement order so the owner's slots are deterministic.
fn game_with_card(players: usize, seed: u64, owner: usize, card_id: &str) -> Game {
    let mut game = Game::with_cards(
        Config {
            players,
            seed,
            additional_action_space_enabled: false,
        },
        card_set_for_game(players, true),
    )
    .expect("experimental-pool game setup");
    move_card_to_played_area(&mut game, owner, card_id);
    if game.public.round == 1 {
        game.public.start_player = owner;
        game.public.active_player = owner;
    }
    game
}

fn placements_left(game: &Game) -> u32 {
    let placed: u32 = game
        .public
        .workers_placed
        .iter()
        .copied()
        .map(u32::from)
        .sum();
    let quota: u32 = game.public.work_quota.iter().copied().map(u32::from).sum();
    quota - placed
}

/// Reveal a round card without breaking the revealed/deck partition
/// (b_ch01 pattern; stage consistency is deliberately not enforced — the
/// swap only decides which action spaces the pool holds).
fn reveal_round_card(game: &mut Game, card: RoundCard) {
    if game.public.revealed.contains(&card) {
        return;
    }
    let at = game
        .hidden_round_deck
        .iter()
        .position(|&hidden| hidden == card)
        .unwrap_or_else(|| panic!("{card:?} must still be in the hidden round deck"));
    let old = game.public.revealed[0];
    game.public.revealed[0] = card;
    game.hidden_round_deck[at] = old;
}

/// The Farmland action needs a plow detail; pick the actor's first legal
/// cell (empty, no stable, Farmland adjacency once a field stands).
fn plow_detail(game: &Game, actor: usize) -> Detail {
    let me = &game.public.players[actor];
    let has_field = me.farm.iter().any(|c| matches!(c.tile, Tile::Field { .. }));
    let neighbors_of = |i: usize| -> Vec<usize> {
        // Farm grid is 5 wide x 3 high (cells 0..15; rooms start at 0 and 5).
        let mut out = vec![];
        if !i.is_multiple_of(5) {
            out.push(i - 1);
        }
        if i % 5 < 4 {
            out.push(i + 1);
        }
        if i >= 5 {
            out.push(i - 5);
        }
        if i + 5 < 15 {
            out.push(i + 5);
        }
        out
    };
    let cell = (0..15)
        .find(|&i| {
            matches!(me.farm[i].tile, Tile::Empty)
                && !me.farm[i].stable
                && (!has_field
                    || neighbors_of(i)
                        .iter()
                        .any(|&j| matches!(me.farm[j].tile, Tile::Field { .. })))
        })
        .expect("a plowable cell exists");
    Detail::Plow { cell }
}

/// Apply ONE placement for the CURRENT active player and assert the actor.
/// The one-shot `apply` auto-declines any printed "may" offer with its
/// default resolution (PR #392 headless contract).
fn place(game: &mut Game, expected_actor: usize, space: Space, detail: Detail) {
    assert_eq!(
        game.public.active_player, expected_actor,
        "turn order diverged from the plan"
    );
    game.apply(Action { space, detail })
        .unwrap_or_else(|error| panic!("placement {space:?} by {expected_actor}: {error}"));
}

/// Same, but pauses on printed "may" offers instead of auto-declining them
/// (`apply_with_decisions`): the phase-end offer queue surfaces as
/// `game.pending` for the caller to resolve.
fn place_dec(game: &mut Game, expected_actor: usize, space: Space, detail: Detail) {
    assert_eq!(
        game.public.active_player, expected_actor,
        "turn order diverged from the plan"
    );
    game.apply_with_decisions(Action { space, detail })
        .unwrap_or_else(|error| panic!("placement {space:?} by {expected_actor}: {error}"));
}

/// Drive the round's work quota with an explicit (actor, space) plan; the
/// last placement ends the work phase and runs the chapter pass (either the
/// quota is exhausted inside the round, or the phase ended and the round
/// advanced with fresh counters). Farmland slots get an adaptive plow
/// detail (a fresh cell per round).
fn run_plan(game: &mut Game, plan: &[(usize, Space)], expose_decisions: bool) {
    let round = game.public.round;
    for &(actor, space) in plan {
        assert_eq!(game.public.round, round);
        assert!(placements_left(game) > 0, "plan exceeds the work quota");
        let detail = if space == Space::Farmland {
            plow_detail(game, actor)
        } else {
            Detail::None
        };
        if expose_decisions {
            place_dec(game, actor, space, detail);
        } else {
            place(game, actor, space, detail);
        }
    }
    assert!(
        placements_left(game) == 0 || game.public.round == round + 1,
        "the plan must fill the work quota exactly"
    );
}

/// The 4p neutral plan: the OWNER's two slots (1st and 5th placements) sit
/// on Forest and Farmland, so no other card or space moves the owner's
/// food while the condition cards are under test.
fn owner_neutral_4p_plan() -> Vec<(usize, Space)> {
    vec![
        (0, Space::Forest),
        (1, Space::DayLaborer),
        (2, Space::GrainSeeds),
        (3, Space::Fishing),
        (0, Space::Farmland),
        (1, Space::Copse),
        (2, Space::Grove),
        (3, Space::Hollow),
    ]
}

/// Actor rotation for a round whose start player is drawn (round 7+): the
/// placements follow seat order from `game.public.start_player`.
fn rotation_plan(game: &Game, spaces: &[Space; 8]) -> Vec<(usize, Space)> {
    let players = game.public.players.len();
    let start = game.public.start_player;
    spaces
        .iter()
        .enumerate()
        .map(|(slot, &space)| ((start + slot) % players, space))
        .collect()
}

const NEUTRAL_SPACES_8: [Space; 8] = [
    Space::Fishing,
    Space::DayLaborer,
    Space::GrainSeeds,
    Space::Farmland,
    Space::TravelingPlayers,
    Space::Copse,
    Space::Grove,
    Space::Hollow,
];

/// Give every player enough food so the default feeding plan on harvest
/// rounds never interferes with the assertions.
fn stock_food(game: &mut Game) {
    for player in &mut game.public.players {
        player.supply.food = 12;
    }
}

/// B140-sow: placing a new good (a plowed cultivation tile) on the farmyard
/// pays 2 food at the work-phase end.
#[test]
fn b140_stable_materials_gains_two_food() {
    let mut game = game_with_card(3, 11, 0, "B140");
    assert_eq!(game.public.round, 1);
    stock_food(&mut game);

    // Owner's first placement: Farmland plows one cultivation tile onto the
    // farmyard - one new farmyard good (spec item_range: fields).
    let detail = plow_detail(&game, 0);
    place(&mut game, 0, Space::Farmland, detail);
    assert_eq!(
        game.public.farmyard_placements.get(&0).copied(),
        Some(1),
        "the plowed tile is one new farmyard good"
    );

    // Remaining five placements (3 players, quota 6) are neutral; the last
    // one ends the work phase and fires the chapter.
    let plan = vec![
        (1, Space::DayLaborer),
        (2, Space::GrainSeeds),
        (0, Space::Grove),
        (1, Space::Hollow),
        (2, Space::Fishing),
    ];
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &plan, false);
    assert_eq!(game.public.round, 2, "no chapter offer -> round advances");
    assert!(game.pending.is_none());
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 2,
        "B140 pays 2 food for the phase's new farmyard good"
    );
}

/// B140-none (contract case): taking seeds into the supply places no new
/// good on the farmyard; B140 stays silent.
#[test]
fn b140_seed_take_stays_silent() {
    let mut game = game_with_card(3, 12, 0, "B140");
    stock_food(&mut game);

    place(&mut game, 0, Space::GrainSeeds, Detail::None);
    assert!(
        !game.public.farmyard_placements.contains_key(&0),
        "no placement -> no ledger entry"
    );

    let plan = vec![
        (1, Space::DayLaborer),
        (2, Space::Farmland),
        (0, Space::Grove),
        (1, Space::Hollow),
        (2, Space::Fishing),
    ];
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &plan, false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "B140 must not fire without a new farmyard good"
    );
}

/// B158-normal: the owner used BOTH Forest and Copse (小さな森) this round,
/// judged from the owner-wise `space_used_by` record while the workers still
/// stand on the spaces.
#[test]
fn b158_pays_five_food_only_when_owner_used_both_watched_spaces() {
    let mut game = game_with_card(4, 13, 0, "B158");
    stock_food(&mut game);

    let plan = vec![
        (0, Space::Forest),
        (1, Space::DayLaborer),
        (2, Space::GrainSeeds),
        (3, Space::Fishing),
        (0, Space::Copse),
        (1, Space::Farmland),
        (2, Space::Grove),
        (3, Space::Hollow),
    ];
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &plan, false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 5,
        "B158 pays 5 food for the owner's own Forest + Copse use"
    );
}

/// B158-not-triggered: only one watched space used by the owner is silent
/// (the Copse slot belongs to another player).
#[test]
fn b158_stays_silent_when_only_one_watched_space_was_used() {
    let mut game = game_with_card(4, 14, 0, "B158");
    stock_food(&mut game);

    let plan = vec![
        (0, Space::Forest),
        (1, Space::DayLaborer),
        (2, Space::GrainSeeds),
        (3, Space::Fishing),
        (0, Space::Farmland),
        (1, Space::Copse),
        (2, Space::Grove),
        (3, Space::Hollow),
    ];
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &plan, false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "one watched space used by the owner is not enough"
    );
}

/// D130-did-not-use-meeting-place: the quiet owner gets the cancellable
/// room-build offer; declining changes nothing and still advances the round.
#[test]
fn d130_offer_pauses_and_decline_keeps_state_and_advances() {
    let mut game = game_with_card(4, 15, 0, "D130");
    stock_food(&mut game);

    run_plan(&mut game, &owner_neutral_4p_plan(), true);
    assert!(
        game.pending.is_some(),
        "D130 must offer after a quiet phase"
    );
    let pending = game.pending.clone().expect("offer pending");
    assert_eq!(pending.player, 0, "seat order: the owner decides first");
    assert!(
        matches!(
            pending.kind,
            agricola_re_ai::pending::PendingKind::WorkPhaseEndBuildRooms { .. }
        ),
        "D130 offers the room build"
    );
    assert_eq!(game.public.round, 1, "the round transition waits");

    // Decline: the round advances and the invariants hold.
    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndBuildRooms { rooms: vec![] })
        .expect("decline resolves");
    assert!(game.pending.is_none());
    assert_eq!(game.public.round, 2, "the queue resumes and advances");
    game.validate().expect("invariants survive the resume");
}

/// D130-used-meeting-place: an owner who used the Meeting Place gets no
/// offer at all (the one-shot apply auto-declines nothing — nothing is
/// offered).
#[test]
fn d130_stays_silent_when_the_meeting_place_was_used() {
    let mut game = game_with_card(4, 16, 0, "D130");
    stock_food(&mut game);

    let mut plan = owner_neutral_4p_plan();
    plan[0] = (0, Space::MeetingPlace);
    run_plan(&mut game, &plan, false);
    assert!(
        game.pending.is_none(),
        "the Meeting Place use suppresses the offer"
    );
    assert_eq!(game.public.round, 2);
}

/// D142: owner on the Clay Pit with the Reed Field free pays 1 vegetable;
/// both occupied pays nothing.
#[test]
fn d142_pays_a_vegetable_only_for_exactly_one_occupied_watched_space() {
    // Case 1: owner on ClayPit, ReedBank free -> vegetable.
    let mut game = game_with_card(4, 17, 0, "D142");
    stock_food(&mut game);
    let plan = vec![
        (0, Space::ClayPit),
        (1, Space::DayLaborer),
        (2, Space::GrainSeeds),
        (3, Space::Fishing),
        (0, Space::Grove),
        (1, Space::Farmland),
        (2, Space::TravelingPlayers),
        (3, Space::Hollow),
    ];
    let veg_before = game.public.players[0].supply.vegetable;
    run_plan(&mut game, &plan, false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.vegetable,
        veg_before + 1,
        "owner on exactly one watched space pays 1 vegetable"
    );

    // Case 2: both watched spaces occupied -> silent.
    let mut game = game_with_card(4, 18, 0, "D142");
    stock_food(&mut game);
    let plan = vec![
        (0, Space::ClayPit),
        (1, Space::ReedBank),
        (2, Space::GrainSeeds),
        (3, Space::Fishing),
        (0, Space::Grove),
        (1, Space::Farmland),
        (2, Space::TravelingPlayers),
        (3, Space::Hollow),
    ];
    let veg_before = game.public.players[0].supply.vegetable;
    run_plan(&mut game, &plan, false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.vegetable, veg_before,
        "two occupied watched spaces block the gain"
    );
}

/// E020: own workers on BOTH seed spaces offer the plow; the acceptance
/// plows a field without a worker.
#[test]
fn e020_offer_plows_one_field_when_both_seed_spaces_were_used() {
    let mut game = game_with_card(4, 19, 0, "E020");
    stock_food(&mut game);
    reveal_round_card(&mut game, RoundCard::VegetableSeeds);

    let plan = vec![
        (0, Space::GrainSeeds),
        (1, Space::DayLaborer),
        (2, Space::Fishing),
        (3, Space::Farmland),
        (0, Space::VegetableSeeds),
        (1, Space::Grove),
        (2, Space::TravelingPlayers),
        (3, Space::Hollow),
    ];
    run_plan(&mut game, &plan, true);
    let pending = game.pending.clone().expect("E020 must offer");
    assert!(matches!(
        pending.kind,
        agricola_re_ai::pending::PendingKind::WorkPhaseEndPlow { .. }
    ));

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndPlow { cell: Some(2) })
        .expect("accept the plow");
    assert_eq!(game.public.round, 2, "the queue resumes and advances");
    assert!(
        matches!(game.public.players[0].farm[2].tile, Tile::Field { .. }),
        "the offered plow placed the field tile"
    );
}

/// E023-no-crop-not-offered (Phase 5 P2, engine side): with an empty plowed
/// field but NO crop in supply, the sow offer never surfaces.
#[test]
fn e023_without_any_crop_is_not_offered() {
    let mut game = game_with_card(4, 30, 0, "E023");
    stock_food(&mut game);
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 0;
    game.public.players[0].supply.vegetable = 0;

    run_plan(&mut game, &owner_neutral_4p_plan(), true);
    assert!(game.pending.is_none(), "no crop in supply -> no sow offer");
    assert_eq!(game.public.round, 2);
}

/// E023: exactly one crop, no bake, cancellable.
#[test]
fn e023_offer_sows_exactly_one_crop() {
    let mut game = game_with_card(4, 20, 0, "E023");
    stock_food(&mut game);
    // The owner needs a plowed empty field and a crop (farm cell 3 keeps the
    // Farmland slot's cell-2 plow legal).
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 2;

    run_plan(&mut game, &owner_neutral_4p_plan(), true);
    let pending = game.pending.clone().expect("E023 must offer");
    match &pending.kind {
        agricola_re_ai::pending::PendingKind::WorkPhaseEndSow {
            max_plantings,
            allow_bake,
            ..
        } => {
            assert_eq!(*max_plantings, 1, "exactly one crop");
            assert!(!*allow_bake, "E023 does not bake");
        }
        other => panic!("E023 offers a sow, got {other:?}"),
    }
    assert_eq!(pending.player, 0);

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
        plantings: vec![Plant {
            cell: 3,
            crop: Crop::Grain,
            extra: false,
        }],
        bake: 0,
    })
    .expect("accept the one-crop sow");
    assert_eq!(game.public.round, 2);
    assert!(
        matches!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ),
        "the grain landed on the offered field"
    );
    assert_eq!(
        game.public.players[0].supply.grain, 1,
        "one grain paid for the planting"
    );
}

/// E026: rounds 7 and 9 only; the acceptance runs BEFORE the harvest, so the
/// sown crop is on the field when the round-7 harvest starts.
#[test]
fn e026_round7_offer_resolves_before_the_harvest_and_round_8_is_silent() {
    let mut game = game_with_card(4, 21, 0, "E026");
    stock_food(&mut game);
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    assert_eq!(game.public.round, 7);
    game.public.players[0].farm[3].tile = Tile::Field {
        crop: None,
        remaining: 0,
    };
    game.public.players[0].supply.grain = 1;

    let plan = rotation_plan(&game, &NEUTRAL_SPACES_8);
    run_plan(&mut game, &plan, true);
    let pending = game.pending.clone().expect("round 7 must offer E026");
    assert_eq!(pending.player, 0);
    assert!(
        matches!(
            pending.kind,
            agricola_re_ai::pending::PendingKind::WorkPhaseEndSow { .. }
        ),
        "E026 offers the sow in round 7"
    );

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
        plantings: vec![Plant {
            cell: 3,
            crop: Crop::Grain,
            extra: false,
        }],
        bake: 0,
    })
    .expect("accept the round-7 sow");
    assert_eq!(
        game.public.round, 8,
        "the offer queue finished and the harvest-round transition completed"
    );
    assert!(
        matches!(
            game.public.players[0].farm[3].tile,
            Tile::Field {
                crop: Some(Crop::Grain),
                ..
            }
        ),
        "the sown crop stands on the field after the round-7 harvest"
    );

    // Round 8 is silent: no offer, the round advances directly.
    let plan8 = rotation_plan(&game, &NEUTRAL_SPACES_8);
    run_plan(&mut game, &plan8, true);
    assert!(game.pending.is_none(), "round 8 is outside 7 and 9");
    assert_eq!(game.public.round, 9);
}

/// E087-round7-before-harvest (Phase 5 P2, engine side): the round-7 offer
/// resolves before the harvest-round transition; the acceptance renovates
/// without a worker and saves exactly one chosen material unit (a 2-room
/// wooden house renovation costs the TARGET material clay 2 + reed 1, so
/// the clay choice makes it clay 1).
#[test]
fn e087_round7_renovation_accept_pays_one_material_less() {
    let mut game = game_with_card(4, 22, 0, "E087");
    stock_food(&mut game);
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    game.public.players[0].house = House::Wood;
    game.public.players[0].farm[0].tile = Tile::Room;
    game.public.players[0].farm[5].tile = Tile::Room;
    // The printed renovation pays the TARGET material (clay for a wooden
    // house): two clay due for two rooms, reed 1.
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.reed = 3;

    let plan = rotation_plan(&game, &NEUTRAL_SPACES_8);
    run_plan(&mut game, &plan, true);
    let pending = game.pending.clone().expect("round 7 must offer E087");
    assert!(
        matches!(
            pending.kind,
            agricola_re_ai::pending::PendingKind::WorkPhaseEndRenovate { .. }
        ),
        "E087 offers the renovation in round 7"
    );
    assert_eq!(game.public.round, 7, "the harvest waits for the offer");

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndRenovate {
        discount_good: Some(Good::Clay),
    })
    .expect("accept the discounted renovation");
    assert_eq!(
        game.public.players[0].house,
        House::Clay,
        "the house moved wood -> clay without a worker"
    );
    assert_eq!(
        game.public.players[0].supply.clay, 4,
        "two material units due minus the E087 discount of one"
    );
    assert_eq!(game.public.players[0].supply.reed, 2, "one reed paid");
    assert_eq!(
        game.public.round, 8,
        "the harvest-round transition completed"
    );
}

/// Phase 5 refine Round 2 (compose engine_invariants P2): the offer payload
/// carries the FULL due — the printed discount is the owner's own choice of
/// ONE material, applied at resolution. With a 2-room wooden house the due
/// is clay 2 + reed 1, and the payload must show exactly that (never the
/// pre-baked clay 1 the earlier build displayed). Choosing reed then
/// discounts exactly the reed unit: clay 2 full, reed 0.
#[test]
fn e087_offer_payload_shows_the_full_due_and_reed_choice_discounts_reed() {
    let mut game = game_with_card(4, 33, 0, "E087");
    stock_food(&mut game);
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    game.public.players[0].house = House::Wood;
    game.public.players[0].farm[0].tile = Tile::Room;
    game.public.players[0].farm[5].tile = Tile::Room;
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.reed = 3;

    let plan = rotation_plan(&game, &NEUTRAL_SPACES_8);
    run_plan(&mut game, &plan, true);
    let pending = game.pending.clone().expect("round 7 must offer E087");
    let (material_cost, reed_cost) = match &pending.kind {
        agricola_re_ai::pending::PendingKind::WorkPhaseEndRenovate {
            material_cost,
            reed_cost,
            ..
        } => (*material_cost, *reed_cost),
        other => panic!("E087 offers the renovation, got {other:?}"),
    };
    assert_eq!(material_cost, 2, "the payload shows the full clay due");
    assert_eq!(reed_cost, 1, "the payload shows the full reed due");

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndRenovate {
        discount_good: Some(Good::Reed),
    })
    .expect("accept the renovation with the reed discount");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.clay, 3,
        "two clay due paid in full (the reed choice never touches clay)"
    );
    assert_eq!(
        game.public.players[0].supply.reed, 3,
        "one reed due minus the chosen reed discount"
    );
    assert_eq!(game.public.round, 8);
}

/// Phase 5 refine Round 2 (compose engine_invariants P2): a discount choice
/// that names a material the renovation does not owe (stone for a
/// wood->clay renovation) is a LEGAL choice — the frozen contract pins all
/// four materials in the choice menu — and simply discounts nothing: the
/// printed due is paid in full, and the payload (the full due) never
/// promised otherwise.
#[test]
fn e087_discount_choice_outside_the_due_pays_the_full_price() {
    let mut game = game_with_card(4, 34, 0, "E087");
    stock_food(&mut game);
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    game.public.players[0].house = House::Wood;
    game.public.players[0].farm[0].tile = Tile::Room;
    game.public.players[0].farm[5].tile = Tile::Room;
    game.public.players[0].supply.clay = 5;
    game.public.players[0].supply.reed = 3;

    let plan = rotation_plan(&game, &NEUTRAL_SPACES_8);
    run_plan(&mut game, &plan, true);
    let pending = game.pending.clone().expect("round 7 must offer E087");
    assert!(matches!(
        pending.kind,
        agricola_re_ai::pending::PendingKind::WorkPhaseEndRenovate { .. }
    ));

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndRenovate {
        discount_good: Some(Good::Stone),
    })
    .expect("a stone choice is a legal material choice");
    assert_eq!(game.public.players[0].house, House::Clay);
    assert_eq!(
        game.public.players[0].supply.clay, 3,
        "no stone is due, so the choice discounts nothing: two clay paid"
    );
    assert_eq!(
        game.public.players[0].supply.reed, 2,
        "one reed paid in full"
    );
    assert_eq!(game.public.round, 8);
}

/// E143: from round 3 on, every clay accumulation space empty pays stone 1 +
/// food 1; round 2 and non-empty pits stay silent.
#[test]
fn e143_round_gate_and_clay_emptiness() {
    // Round 3, both clay accumulation spaces emptied (zero entries read as
    // "nothing standing").
    let mut game = game_with_card(4, 23, 0, "E143");
    stock_food(&mut game);
    for _ in 0..2 {
        game.start_round().expect("round start must succeed");
    }
    assert_eq!(game.public.round, 3);
    game.public.accumulations.insert(Space::ClayPit, 0);
    game.public.accumulations.insert(Space::Hollow, 0);
    let stone_before = game.public.players[0].supply.stone;
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &owner_neutral_4p_plan(), false);
    assert_eq!(game.public.round, 4);
    assert_eq!(game.public.players[0].supply.stone, stone_before + 1);
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 1,
        "E143 pays stone 1 + food 1"
    );

    // Round 2 is before the printed gate.
    let mut game = game_with_card(4, 24, 0, "E143");
    stock_food(&mut game);
    game.public.accumulations.insert(Space::ClayPit, 0);
    game.public.accumulations.insert(Space::Hollow, 0);
    let stone_before = game.public.players[0].supply.stone;
    run_plan(&mut game, &owner_neutral_4p_plan(), false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.stone, stone_before,
        "round 2 is too early for E143"
    );

    // Clay still standing blocks the gain even in round 3+.
    let mut game = game_with_card(4, 25, 0, "E143");
    stock_food(&mut game);
    for _ in 0..2 {
        game.start_round().expect("round start must succeed");
    }
    game.public.accumulations.insert(Space::ClayPit, 2);
    game.public.accumulations.insert(Space::Hollow, 0);
    let stone_before = game.public.players[0].supply.stone;
    run_plan(&mut game, &owner_neutral_4p_plan(), false);
    assert_eq!(game.public.players[0].supply.stone, stone_before);
}

/// E158: one food per stone accumulation space holding stone, counted from
/// the board (player-independent); nothing standing pays nothing.
#[test]
fn e158_pays_per_stone_holding_quarry() {
    let mut game = game_with_card(4, 26, 0, "E158");
    stock_food(&mut game);
    game.public.accumulations.insert(Space::WesternQuarry, 2);
    game.public.accumulations.insert(Space::EasternQuarry, 1);
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &owner_neutral_4p_plan(), false);
    assert_eq!(game.public.round, 2);
    assert_eq!(
        game.public.players[0].supply.food,
        food_before + 2,
        "two stone-holding quarries pay 2 food"
    );

    let mut game = game_with_card(4, 27, 0, "E158");
    stock_food(&mut game);
    game.public.accumulations.insert(Space::WesternQuarry, 0);
    game.public.accumulations.insert(Space::EasternQuarry, 0);
    let food_before = game.public.players[0].supply.food;
    run_plan(&mut game, &owner_neutral_4p_plan(), false);
    assert_eq!(
        game.public.players[0].supply.food, food_before,
        "no stone standing pays nothing"
    );
}

/// Two owners with phase-end offers (E026 日時計 on seat 0, D130 日曜大工 on
/// seat 1) in round 7: the offer queue resolves in seat order — the first
/// owner declines, the second owner's offer surfaces next, and the round
/// only advances after the last decision.
#[test]
fn multiple_owners_resolve_in_seat_order_before_the_round_advances() {
    let mut game = game_with_card(4, 28, 0, "E026");
    move_card_to_played_area(&mut game, 1, "D130");
    stock_food(&mut game);
    for _ in 0..6 {
        game.start_round().expect("round start must succeed");
    }
    for player in &mut game.public.players {
        player.farm[3].tile = Tile::Field {
            crop: None,
            remaining: 0,
        };
        player.supply.grain = 1;
    }

    let plan = rotation_plan(&game, &NEUTRAL_SPACES_8);
    run_plan(&mut game, &plan, true);
    let first = game.pending.clone().expect("first owner's offer");
    assert_eq!(first.player, 0, "seat order: player 0 decides first");
    assert_eq!(game.public.round, 7, "the round transition waits");

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndSow {
        plantings: vec![],
        bake: 0,
    })
    .expect("player 0 declines");
    let second = game.pending.clone().expect("second owner's offer");
    assert_eq!(second.player, 1, "the queue moves to the next seat");
    assert!(
        matches!(
            second.kind,
            agricola_re_ai::pending::PendingKind::WorkPhaseEndBuildRooms { .. }
        ),
        "D130's room-build offer is queued second"
    );

    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndBuildRooms { rooms: vec![] })
        .expect("player 1 declines");
    assert!(game.pending.is_none());
    assert_eq!(game.public.round, 8, "the round advances after the queue");
}

/// Saved-game shape: a real serialized state with the chapter ledgers
/// stripped keeps loading through the serde defaults, and empty maps stay
/// out of the serialized bytes (byte-stable round trips).
#[test]
fn chapter_ledgers_are_serde_defaults_and_stay_out_of_empty_serialization() {
    let game = Game::with_cards(
        Config {
            players: 2,
            seed: 7,
            additional_action_space_enabled: false,
        },
        card_set_for_game(2, true),
    )
    .expect("game setup");
    let mut stripped = serde_json::to_value(&game.public).expect("serialize public state");
    let object = stripped.as_object_mut().expect("public state is an object");
    object.remove("space_used_by");
    object.remove("farmyard_placements");

    let state: agricola_re_ai::model::PublicState =
        serde_json::from_value(stripped).expect("a pre-chapter PublicState still loads");
    assert!(state.space_used_by.is_empty());
    assert!(state.farmyard_placements.is_empty());

    // Empty maps are skipped in the serialized bytes.
    let serialized = serde_json::to_string(&state).expect("serialize");
    assert!(
        !serialized.contains("space_used_by"),
        "empty ledgers stay out of the saved-game bytes"
    );
    assert!(!serialized.contains("farmyard_placements"));
}

/// The per-round offer ledger gates repeats: a declined offer is not offered
/// again within the same phase, and the ledger resets at the next round
/// start (fresh offer the following phase).
#[test]
fn offer_ledger_gates_repeats_within_a_phase_and_resets_next_round() {
    let mut game = game_with_card(4, 29, 0, "D130");
    stock_food(&mut game);

    run_plan(&mut game, &owner_neutral_4p_plan(), true);
    assert!(game.pending.is_some());
    game.resolve_pending_and_resume(PendingResolution::WorkPhaseEndBuildRooms { rooms: vec![] })
        .expect("decline");
    assert_eq!(game.public.round, 2);
    assert!(game.pending.is_none(), "one offer per card per phase");

    // Next round: the ledger reset re-arms the offer.
    run_plan(&mut game, &owner_neutral_4p_plan(), true);
    assert!(
        game.pending.is_some(),
        "the per-round ledger reset re-arms the offer"
    );
}

/// Phase 5 refine (compose Round 2 audit, spec_edge P2): the nine
/// hand-authored spec files of this chapter name the unified
/// `work_phase_end` trigger site — the same token the frozen contract JSONs
/// (data/bga-card-tests/{ID}.json) and `EventKind::WorkPhaseEnd` use, with
/// the mixed `after_work_phase` / `end_of_work_phase` tokens retired.
/// E026 stays on its builder-authored token (`after_work_phase` in the
/// frozen scripts/build_bga_card_specs.py + data/bga-card-specs/E026.json);
/// its player-count gate is pinned by the contract's min_players=4 and the
/// runtime MinimumPlayers(4) guard instead of a spec-side token change.
#[test]
fn spec_trigger_tokens_match_the_frozen_work_phase_end_contracts() {
    for card_id in [
        "B140", "B158", "D130", "D142", "E020", "E023", "E087", "E143", "E158",
    ] {
        let path = format!("data/bga-card-specs/{card_id}.json");
        let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));
        let spec: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|err| panic!("parse {path}: {err}"));
        let effects = spec["effects"].as_array().expect("effects array");
        assert!(
            !effects.is_empty(),
            "{card_id}: the resolved spec carries at least one effect"
        );
        for (index, effect) in effects.iter().enumerate() {
            assert_eq!(
                effect["trigger"].as_str(),
                Some("work_phase_end"),
                "{card_id} effects[{index}]: spec trigger token must be the unified work_phase_end"
            );
        }
    }

    // E026 is builder-authored and frozen: the authored token stays, the
    // 4-player gate lives in the runtime guard (see the contract pin).
    let raw = std::fs::read_to_string("data/bga-card-specs/E026.json").expect("read E026");
    let spec: serde_json::Value = serde_json::from_str(&raw).expect("parse E026");
    assert_eq!(
        spec["effects"][0]["trigger"].as_str(),
        Some("after_work_phase"),
        "E026: the frozen builder-authored spec keeps its authored token"
    );
}

/// Phase 5 refine (compose Round 2 audit, spec_edge P2): the A–D deck specs
/// pin the consul-dirigens card-number rule in `bga.eligibility` exactly as
/// `tests/test_bga_card_eligibility.py::test_spec_snapshots_follow_the_ledger`
/// demands (its B151/B160 precedent — card-number range 148–168, no/no/yes —
/// is a DECK A–D rule). Deck E cards stay `unknown` in the spec snapshot
/// because the base ledger leaves deck E unresolved; their 4-player gate is
/// carried by the frozen contract's `min_players=4` pin plus the runtime
/// `CardRequirement::MinimumPlayers(4)` / `MinimumOccupations(4)` guards.
#[test]
fn spec_eligibility_pins_match_the_base_ledger() {
    let expected: &[(&str, &str, &str, &str)] = &[
        ("B140", "no", "yes", "yes"),
        ("B158", "no", "no", "yes"),
        ("D130", "no", "yes", "yes"),
        ("D142", "no", "yes", "yes"),
        ("E020", "unknown", "unknown", "unknown"),
        ("E023", "unknown", "unknown", "unknown"),
        ("E087", "unknown", "unknown", "unknown"),
        ("E143", "unknown", "unknown", "unknown"),
        ("E158", "unknown", "unknown", "unknown"),
    ];
    for (card_id, two, three, four) in expected {
        let path = format!("data/bga-card-specs/{card_id}.json");
        let raw = std::fs::read_to_string(&path).unwrap_or_else(|err| panic!("read {path}: {err}"));
        let spec: serde_json::Value =
            serde_json::from_str(&raw).unwrap_or_else(|err| panic!("parse {path}: {err}"));
        let eligibility = &spec["bga"]["eligibility"];
        let actual = (
            eligibility["2"].as_str().expect("2p eligibility"),
            eligibility["3"].as_str().expect("3p eligibility"),
            eligibility["4"].as_str().expect("4p eligibility"),
        );
        assert_eq!(
            actual,
            (*two, *three, *four),
            "{card_id}: spec bga.eligibility must follow the base-ledger snapshot rule"
        );
    }
}
