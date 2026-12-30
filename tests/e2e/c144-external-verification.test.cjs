"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  playOccupation,
  saveReload,
  start,
} = require("./support/verify-batch7.cjs");
const {definitionMap, openBrowser} = require("./optional-choice-helpers.cjs");

// C144 Reed Roof Renovator (occupation, cost 0, 0 points, eligible 3-4p):
//   * "Each time another player renovates, you immediately gain 1 reed."
//   * "In a 3-player game, when you play this card you immediately gain 1 reed."
// Spec cases (data/bga-card-specs/C144.json, data/bga-card-tests/C144.json):
//   C144-three-player, C144-two-or-four-player,
//   C144-other-renovation, C144-owner-renovation.
// The simulator/Rust contract lives in tests/c144_reed_roof_renovator.rs;
// this file proves the same effects through the canonical Web route:
// a real dealt hand via /api/new, the occupation played through the
// browser Lessons UI, other seats renovating on their own CPU turns,
// the owner's own room build / renovation as negatives, and save/reload.
//
// Accounting: every human action runs as one bundle (the /api/play response
// already contains the CPU turns until the next human turn). The driver
// never takes reed_bank and feeding never crafts with reed, so
//   owner reed delta == (# other-seat renovations) + own action reed effect
// (0 for idle/gather/room-build actions, -1 for the owner's own renovation
// payment) must hold in every bundle. Adjacent house upgrades count as one
// renovation; a wood->stone window is conservatively counted as 1..2.

const CARD = "C144";

// Feeding priorities without reed crafting (no basketry), so resolving a
// harvest can never spend the owner's reed and hide/confuse a C144 gain.
const FEED_NO_REED = [
  "stored_food", "joinery", "pottery", "vegetables", "grain",
  "sheep", "boar", "cattle",
];

const SAFE_IDLE = [
  "day_laborer", "fishing", "grain_seeds", "traveling_players",
  "forest", "copse", "grove", "clay_pit", "hollow",
];

function legalSpaces(view) {
  return view.legal || view.available || [];
}

function roomsOf(playerState) {
  return playerState.farm.filter(cell => cell.tile === "Room").length;
}

// House upgrade steps: adjacent upgrades are one renovation; a direct
// wood->stone window is ambiguous (one direct renovation paying 1 reed, or
// two renovations in separate turns paying 2 reed), so return both bounds.
function houseSteps(before, after) {
  if (before === after) return {min: 0, max: 0};
  if (before === "wood" && after === "clay") return {min: 1, max: 1};
  if (before === "clay" && after === "stone") return {min: 1, max: 1};
  if (before === "wood" && after === "stone") return {min: 1, max: 2};
  throw new Error(`unexpected house transition ${before} -> ${after}`);
}

class SeedAbort extends Error {}

async function finishHarvestNoReed(api, view) {
  let current = view;
  while (current.harvest) {
    if (current.harvest.phase === "feeding") {
      current = await api("/api/harvest", {
        feeding: {
          priorities: FEED_NO_REED,
          preserve_pairs_first: false,
          extra_crafting: [],
        },
      });
    } else if (current.harvest.phase === "breeding") {
      current = await api("/api/harvest", {breeding: {births: []}});
    } else {
      throw new SeedAbort(`unexpected harvest phase ${current.harvest.phase}`);
    }
  }
  return current;
}

// Resolve decisions/harvests that the Web route may pause on after an
// action. The only decision expected here is the post-renovation free
// stable offer (e013_renovation_stable), which the owner declines; its
// decline must not change reed (checked by the bundle accounting).
async function resolvePauses(api, view) {
  let current = view;
  let sawHarvest = false;
  for (let guard = 0; guard < 24; guard++) {
    if (current.decision) {
      if (current.decision.type !== "e013_renovation_stable") {
        throw new SeedAbort(`unexpected decision ${current.decision.type}`);
      }
      current = await api("/api/decision", {
        decision_id: current.decision.decision_id,
        stable_cell: null,
      });
      continue;
    }
    if (current.harvest) {
      sawHarvest = true;
      current = await finishHarvestNoReed(api, current);
      continue;
    }
    return {view: current, sawHarvest};
  }
  throw new SeedAbort("pause resolution did not settle");
}

function makeTracker() {
  return {totalCpuRenovations: 0, leakChecked: false};
}

// Play one human action and verify the exact reed accounting for the bundle.
async function advance(api, view, space, detail, ownReedEffect, tracker, label) {
  const before = view.public;
  const raw = await api("/api/play", {space, detail});
  const {view: next, sawHarvest} = await resolvePauses(api, raw);
  const after = next.public;

  let cpuMin = 0;
  let cpuMax = 0;
  const renovators = [];
  for (let seat = 1; seat < after.players.length; seat++) {
    const steps = houseSteps(before.players[seat].house, after.players[seat].house);
    cpuMin += steps.min;
    cpuMax += steps.max;
    if (steps.min > 0) renovators.push({seat, ...steps});
  }
  const delta = after.players[0].supply.reed - before.players[0].supply.reed;
  const expectedMin = cpuMin + ownReedEffect;
  const expectedMax = cpuMax + ownReedEffect;
  assert.ok(
    delta >= expectedMin && delta <= expectedMax,
    `${label}: owner reed delta ${delta} outside expected ` +
      `[${expectedMin}, ${expectedMax}] (other-seat renovations ` +
      `${cpuMin}..${cpuMax}, own effect ${ownReedEffect}, round ${after.round})`,
  );
  tracker.totalCpuRenovations += cpuMin;

  // Leak evidence on a clean bundle: same round, no harvest crossed, the
  // renovating seat placed exactly one worker, and its house upgrade is an
  // unambiguous one-step renovation. Its payment is then identifiable from
  // its own supply deltas (2 clay + 1 reed, or 2 clay + 1 wood tender);
  // a C144 reed leaking to the renovator would break that identity.
  if (!sawHarvest && after.round === before.round && renovators.length === 1 &&
      renovators[0].min === 1 && renovators[0].max === 1) {
    const seat = renovators[0].seat;
    const placedDelta = after.workers_placed[seat] - before.workers_placed[seat];
    if (placedDelta === 1) {
      const b = before.players[seat].supply;
      const a = after.players[seat].supply;
      const reedPaid = a.reed === b.reed - 1 && a.clay === b.clay - 2 && a.wood === b.wood;
      const woodPaid = a.reed === b.reed && a.clay === b.clay - 2 && a.wood === b.wood - 1;
      if (reedPaid || woodPaid) tracker.leakChecked = true;
    }
  }
  return next;
}

function pickGather(view, wants) {
  const legal = legalSpaces(view);
  for (const [needed, spaces] of wants) {
    if (!needed) continue;
    const space = spaces.find(candidate => legal.includes(candidate));
    if (space) return space;
  }
  return SAFE_IDLE.find(candidate => legal.includes(candidate)) || null;
}

function roomCell(view) {
  const hinted = view.detail_hints?.farm_expansion?.room_cells || [];
  if (hinted.length > 0) return hinted[0];
  const farm = view.public.players[0].farm;
  const neighborsOf = index => {
    const row = Math.floor(index / 5);
    const col = index % 5;
    const cells = [];
    if (row > 0) cells.push(index - 5);
    if (row < 2) cells.push(index + 5);
    if (col > 0) cells.push(index - 1);
    if (col < 4) cells.push(index + 1);
    return cells;
  };
  return farm.findIndex((cell, index) =>
    cell.tile === "Empty" && !cell.stable &&
    neighborsOf(index).some(neighbour => farm[neighbour]?.tile === "Room"));
}

test("C144: 3-player on-play reed, other-seat renovations, own room/renovation negatives, save/replay", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: [CARD]});
  const {api, errors} = ctx;
  const outcomes = [];
  let completed = false;

  for (let seed = ctx.seed; seed < ctx.seed + 8 && !completed; seed++) {
    let view = ctx.view;
    if (seed !== ctx.seed) {
      view = await api("/api/new", {
        players: 3, seed, budget: 1, card_set: ctx.deal.card_set,
      });
      if (!view.hand.includes(CARD)) continue;
    }
    const tracker = makeTracker();
    let roomBuilt = false;
    let ownRenovated = false;
    try {
      const startRooms = roomsOf(view.public.players[0]);
      const reedBeforePlay = view.public.players[0].supply.reed;

      // Play C144 through the browser Lessons UI (real dealt hand, cost 0).
      view = await playOccupation(ctx, CARD, "lessons");
      const owner = view.public.players[0];
      assert.ok(owner.played_cards.includes(CARD), "C144 is in the played area");
      assert.equal(
        owner.supply.reed, reedBeforePlay + 1,
        "C144-three-player: playing in a 3-player game immediately gains 1 reed",
      );
      view = await saveReload(ctx, loaded => {
        assert.deepEqual(loaded.public, view.public, "save/reload after on-play");
      });

      let phase1Steps = 0;
      let roomSteps = 0;
      let ownSteps = 0;
      for (let step = 0; step < 240 && !completed; step++) {
        if (view.decision || view.harvest) {
          view = (await resolvePauses(api, view)).view;
          continue;
        }
        if (ownRenovated) {
          assert.ok(tracker.totalCpuRenovations >= 2,
            "at least two other-seat renovations observed");
          assert.ok(tracker.leakChecked,
            "clean renovator-payment bundle observed (no leak)");
          assert.ok(roomBuilt, "room-only negative observed");
          assert.equal(roomsOf(view.public.players[0]), startRooms + 1,
            "exactly the one deliberately built extra room was added by the owner");
          await saveReload(ctx, loaded => {
            assert.deepEqual(loaded.public, view.public,
              "save/reload after own renovation");
            assert.ok(loaded.public.players[0].played_cards.includes(CARD));
          });
          completed = true;
          break;
        }
        const current = view.public.players[0];
        const legal = legalSpaces(view);
        assert.equal(view.public.finished, false, "game finished during setup");

        if (tracker.totalCpuRenovations >= 2 && tracker.leakChecked && !roomBuilt) {
          // Phase 2 (negative): owner builds a room only. No renovation, so
          // the bundle expectation is own effect 0 (+ any CPU renovations).
          if (++roomSteps > 40 || view.public.round >= 13) {
            throw new SeedAbort(
              `room phase exceeded budget at round ${view.public.round}`,
            );
          }
          const cell = roomCell(view);
          if (legal.includes("farm_expansion") && cell >= 0 &&
              current.supply.wood >= 1) {
            const roomsBefore = roomsOf(current);
            view = await advance(
              api, view, "farm_expansion",
              {Build: {rooms: [cell], stables: []}}, 0, tracker,
              "owner room-only build",
            );
            assert.equal(roomsOf(view.public.players[0]), roomsBefore + 1,
              "the room-only build actually built a room");
            assert.equal(view.public.players[0].house, current.house,
              "room-only build does not renovate the house");
            roomBuilt = true;
            continue;
          }
          const space = pickGather(view, [
            [current.supply.wood < 2, ["forest", "copse", "grove"]],
            [current.supply.food < 4, ["day_laborer", "fishing"]],
          ]);
          if (!space) throw new SeedAbort("no wood-gathering space for room phase");
          view = await advance(api, view, space, "None", 0, tracker, "gather wood for room");
          continue;
        }

        if (roomBuilt && !ownRenovated) {
          // Phase 3 (negative): owner's own renovation pays 1 reed and must
          // gain nothing from C144 (expected own effect -1).
          if (++ownSteps > 60 || view.public.round >= 14) {
            throw new SeedAbort(
              `own-renovation phase exceeded budget at round ${view.public.round}`,
            );
          }
          if (legal.includes("house_redevelopment") &&
              current.supply.clay >= 2 && current.supply.reed >= 1 &&
              current.house === "wood") {
            view = await advance(
              api, view, "house_redevelopment",
              {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
              -1, tracker, "owner own renovation",
            );
            assert.equal(view.public.players[0].house, "clay",
              "the owner's own renovation really renovated wood -> clay");
            ownRenovated = true;
            continue;
          }
          const space = pickGather(view, [
            [current.supply.clay < 2, ["clay_pit", "hollow"]],
            [current.supply.food < 4, ["day_laborer", "fishing"]],
          ]);
          if (!space) throw new SeedAbort("no clay-gathering space for renovation phase");
          view = await advance(api, view, space, "None", 0, tracker, "gather clay for own renovation");
          continue;
        }

        // Phase 1 gathering: clay/wood/food only, never reed_bank.
        if (++phase1Steps > 80 || view.public.round > 12) {
          throw new SeedAbort(
            `round ${view.public.round} reached with cpuRenovations=${tracker.totalCpuRenovations} leakChecked=${tracker.leakChecked}`,
          );
        }
        const space = pickGather(view, [
          [current.supply.food < 3, ["day_laborer", "fishing"]],
          [current.supply.clay < 2, ["clay_pit", "hollow"]],
          [current.supply.wood < 1, ["forest", "copse", "grove"]],
        ]);
        if (!space) throw new SeedAbort(`no safe idle space at round ${view.public.round}`);
        view = await advance(api, view, space, "None", 0, tracker, "phase-1 idle");
      }
    } catch (error) {
      if (!(error instanceof SeedAbort)) throw error;
      outcomes.push(
        `seed ${seed}: ${error.message} ` +
        `(cpuRenovations=${tracker.totalCpuRenovations} leakChecked=${tracker.leakChecked})`,
      );
      continue;
    }
    if (!completed) {
      outcomes.push(
        `seed ${seed}: cpuRenovations=${tracker.totalCpuRenovations} ` +
        `leakChecked=${tracker.leakChecked} roomBuilt=${roomBuilt} ownRenovated=${ownRenovated}`,
      );
    }
  }

  assert.ok(completed, `no genuine 3-player C144 game completed: ${outcomes.join("; ")}`);
  assert.deepEqual(errors, []);
});

test("C144: 4-player on-play gives no reed (C144-two-or-four-player)", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: [CARD]});
  const {errors} = ctx;
  const reedBeforePlay = ctx.view.public.players[0].supply.reed;
  let view = await playOccupation(ctx, CARD, "lessons");
  assert.ok(view.public.players[0].played_cards.includes(CARD), "C144 played in 4-player game");
  assert.equal(
    view.public.players[0].supply.reed, reedBeforePlay,
    "C144-two-or-four-player: no immediate reed outside a 3-player game",
  );
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public, "save/reload after 4-player on-play");
  });
  assert.deepEqual(errors, []);
});

test("C144: excluded from the 2-player pool, present for 3 players", {
  timeout: 120000,
}, async t => {
  const {page, errors} = await openBrowser(t);
  const defs2 = await definitionMap(page, 2);
  assert.equal(defs2.C144, undefined,
    "C144 is not eligible/dealt in a 2-player game (spec eligibility 2: no)");
  const defs3 = await definitionMap(page, 3);
  assert.ok(defs3.C144, "C144 is in the real 3-player card pool");
  assert.deepEqual(errors, []);
});
