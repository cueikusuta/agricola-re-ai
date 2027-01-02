"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  playOccupation,
  saveReload,
  start,
} = require("./support/verify-batch7.cjs");
const h = require("./card-batch3-helpers.cjs");

// C144 Reed Roof Renovator (occupation, cost 0, 0 points, eligible 3-4p):
//   * "Each time another player renovates, you immediately gain 1 reed."
//   * "In a 3-player game, when you play this card you immediately gain 1 reed."
// Spec cases (data/bga-card-specs/C144.json, data/bga-card-tests/C144.json):
//   C144-three-player, C144-two-or-four-player,
//   C144-other-renovation, C144-owner-renovation.
// The simulator/Rust contract lives in tests/c144_reed_roof_renovator.rs;
// this file proves the same effects through the canonical Web route:
// real dealt hands via /api/new, the occupation played through the
// browser Lessons UI, other seats renovating on their own CPU turns,
// the owner's own room build / renovation as negatives, and save/reload.
//
// Accounting: every human action runs as one bundle (the /api/play response
// already contains the CPU turns until the next human turn). The driver
// never crafts with reed while feeding (basketry is last priority and
// stored food is kept high), so in every bundle
//   owner reed delta == (# other-seat renovations) + own action reed effect
// must hold. Adjacent house upgrades count as one renovation; a
// wood->stone window is conservatively counted as 1..2.

const CARD = "C144";

// The engine requires every feeding source exactly once. Basketry (the
// only reed-crafting source) is last, and the driver keeps stored food at
// 6+ before harvests, so resolving a harvest never spends the owner's
// reed and cannot hide/confuse a C144 gain.
const FEED_NO_REED = [
  "stored_food", "joinery", "pottery", "vegetables", "grain",
  "sheep", "boar", "cattle", "basketry",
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

function houseSteps(before, after) {
  if (before === after) return {min: 0, max: 0};
  if (before === "wood" && after === "clay") return {min: 1, max: 1};
  if (before === "clay" && after === "stone") return {min: 1, max: 1};
  if (before === "wood" && after === "stone") return {min: 1, max: 2};
  throw new Error(`unexpected house transition ${before} -> ${after}`);
}

class SeedAbort extends Error {}



async function finishHarvestNoReed(send, view) {
  let current = view;
  while (current.harvest) {
    if (current.harvest.phase === "feeding") {
      current = await send("/api/harvest", {
        feeding: {
          priorities: FEED_NO_REED,
          preserve_pairs_first: false,
          extra_crafting: [],
        },
      });
    } else if (current.harvest.phase === "breeding") {
      current = await send("/api/harvest", {breeding: {births: []}});
    } else {
      throw new SeedAbort(`unexpected harvest phase ${current.harvest.phase}`);
    }
  }
  return current;
}

// The only decision expected is the post-renovation free stable offer
// (e013_renovation_stable), which the owner declines; its decline must not
// change reed (checked by the bundle accounting).
async function resolvePauses(send, view) {
  let current = view;
  let sawHarvest = false;
  for (let guard = 0; guard < 24; guard++) {
    if (current.decision) {
      if (current.decision.type !== "e013_renovation_stable") {
        throw new SeedAbort(`unexpected decision ${current.decision.type}`);
      }
      current = await send("/api/decision", {
        decision_id: current.decision.decision_id,
        stable_cell: null,
      });
      continue;
    }
    if (current.harvest) {
      sawHarvest = true;
      current = await finishHarvestNoReed(send, current);
      continue;
    }
    return {view: current, sawHarvest};
  }
  throw new SeedAbort("pause resolution did not settle");
}

function makeTracker() {
  return {totalCpuRenovations: 0, leakChecked: false};
}

// Play one human action and verify the reed accounting for the bundle.
// Every own action's reed effect is independently computed from the pre-action
// accumulation pile or the ordinary printed payment. A clean single renovation
// must independently prove both the renovator payment and the owner's +1.
async function advance(send, view, space, detail, ownReedEffect, tracker, label) {
  const before = view.public;
  if (space === "reed_bank") {
    assert.ok(Number.isInteger(before.accumulations.reed_bank) && before.accumulations.reed_bank > 0,
      "reed bank must contain an independently observed take");
    ownReedEffect = before.accumulations.reed_bank;
  }
  const raw = await send("/api/play", {space, detail});
  const {view: next, sawHarvest} = await resolvePauses(send, raw);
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
  assert.equal(typeof ownReedEffect, "number");
  // A multi-step house change is not a proof of exact count. In particular,
  // never use that ambiguity to pass the owner's build/renovation negative.
  if ((space === "farm_expansion" || space === "house_redevelopment") && cpuMin !== cpuMax) {
    throw new SeedAbort("ambiguous simultaneous CPU renovation count during owner construction");
  }
  assert.ok(
    delta >= cpuMin + ownReedEffect && delta <= cpuMax + ownReedEffect,
    `${label}: owner reed delta ${delta} outside expected ` +
      `[${cpuMin + ownReedEffect}, ${cpuMax + ownReedEffect}] ` +
      `(round ${after.round})`,
  );
  tracker.totalCpuRenovations += cpuMin;

  // Leak evidence on a clean bundle: same round, no harvest crossed, the
  // renovating seat placed exactly one worker, and its house upgrade is an
  // unambiguous one-step renovation. Its payment is then identifiable from
  // its own ordinary supply deltas (one material per existing room + 1 reed).
  // Wood-substitution bundles are not used as the decisive proof: a
  // leaked reed could otherwise mask an ordinary reed payment.
  // a C144 reed leaking to the renovator would break that identity.
  if (!sawHarvest && after.round === before.round && renovators.length === 1 &&
      renovators[0].min === 1 && renovators[0].max === 1) {
    const seat = renovators[0].seat;
    const placedDelta = after.workers_placed[seat] - before.workers_placed[seat];
    if (placedDelta === 1) {
      const b = before.players[seat].supply;
      const a = after.players[seat].supply;
      const oldHouse = before.players[seat].house;
      const newHouse = after.players[seat].house;
      const rooms = roomsOf(before.players[seat]);
      const material = oldHouse === "wood" && newHouse === "clay" ? "clay" :
        oldHouse === "clay" && newHouse === "stone" ? "stone" : null;
      const paidMaterial = material && roomsOf(after.players[seat]) === rooms &&
        a[material] === b[material] - rooms;
      const reedPaid = a.reed === b.reed - 1 && a.wood === b.wood;
      if (paidMaterial && reedPaid && cpuMin === 1 && cpuMax === 1) {
        assert.equal(delta - ownReedEffect, 1,
          "one independently paid other-seat renovation transfers exactly one reed to owner");
        tracker.leakChecked = true;
        console.log(`C144 clean renovation: seat=${seat} ${oldHouse}->${newHouse} rooms=${rooms} nativeReed=${ownReedEffect} ownerDelta=${delta}`);
      }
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

async function saveReloadView(page, send, currentView) {
  const saved = await send("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  const response = await page.request.post(h.endpoint("/api/load"), {
    headers: {"content-type": "application/json"},
    data: saved.save_text,
  });
  const text = await response.text();
  assert.equal(response.ok(), true, `/api/load: ${text.slice(0, 400)}`);
  const loaded = JSON.parse(text);
  assert.deepEqual(loaded.public, currentView.public, "save/load public state");
  await h.syncPage(page);
  return loaded;
}

// 4-player variant: assert no immediate reed (C144-two-or-four-player).
async function dealAndPlay4(page, send, cardSet, seed) {
  let view = await h.startGame(send, 4, cardSet, seed);
  if (!view.hand.includes(CARD)) return null;
  const reedBeforePlay = view.public.players[0].supply.reed;
  await h.syncPage(page);
  const played = await h.uiPlay(page, "lessons", async () => {
    await page.locator("#occupation").selectOption(CARD);
  });
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes(CARD),
    "C144 is in the played area");
  assert.equal(
    view.public.players[0].supply.reed, reedBeforePlay,
    "C144-two-or-four-player: no immediate reed in a 4-player game",
  );
  return view;
}

// Deal a 3-player game with C144 in the human hand and play it through the
// browser Lessons UI; assert the immediate +1 reed (C144-three-player).
async function dealAndPlay3(page, send, cardSet, seed) {
  let view = await h.startGame(send, 3, cardSet, seed);
  if (!view.hand.includes(CARD)) return null;
  const reedBeforePlay = view.public.players[0].supply.reed;
  await h.syncPage(page);
  const played = await h.uiPlay(page, "lessons", async () => {
    await page.locator("#occupation").selectOption(CARD);
  });
  view = played.view;
  assert.ok(view.public.players[0].played_cards.includes(CARD),
    "C144 is in the played area");
  assert.equal(
    view.public.players[0].supply.reed, reedBeforePlay + 1,
    "C144-three-player: playing in a 3-player game immediately gains 1 reed",
  );
  return view;
}

test("C144: 3-player on-play reed via browser Lessons (C144-three-player)", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: [CARD]});
  const {errors} = ctx;
  const reedBeforePlay = ctx.view.public.players[0].supply.reed;
  const view = await playOccupation(ctx, CARD, "lessons");
  assert.ok(view.public.players[0].played_cards.includes(CARD),
    "C144 is in the played area");
  assert.equal(
    view.public.players[0].supply.reed, reedBeforePlay + 1,
    "C144-three-player: playing in a 3-player game immediately gains 1 reed",
  );
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public, "save/reload after on-play");
    assert.ok(loaded.public.players[0].played_cards.includes(CARD));
  });
  assert.deepEqual(errors, []);
});

test("C144: 4-player on-play gives no reed (C144-two-or-four-player)", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 4, cardIds: [CARD]});
  const {errors} = ctx;
  const reedBeforePlay = ctx.view.public.players[0].supply.reed;
  const view = await playOccupation(ctx, CARD, "lessons");
  assert.ok(view.public.players[0].played_cards.includes(CARD),
    "C144 is in the played area");
  assert.equal(
    view.public.players[0].supply.reed, reedBeforePlay,
    "C144-two-or-four-player: no immediate reed in a 4-player game",
  );
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public, view.public, "save/reload after on-play");
    assert.ok(loaded.public.players[0].played_cards.includes(CARD));
  });
  assert.deepEqual(errors, []);
});

test("C144: other-seat renovations each grant the owner 1 reed (4-player)", {
  timeout: 300000,
}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const cardSet = await h.cardSetFor(send, 4, [CARD]);
  let completed = false;
  let drives = 0;
  let winningSeed = 0;
  const startedAt = Date.now();

  for (let seed = 1; seed <= 80 && !completed && drives < 12; seed++) {
    let view = await dealAndPlay4(page, send, cardSet, seed);
    if (!view) continue;
    drives++;
    view = await saveReloadView(page, send, view);
    const tracker = makeTracker();
    try {
      for (let step = 0; step < 220 && !completed; step++) {
        if (view.decision || view.harvest) {
          view = (await resolvePauses(send, view)).view;
          continue;
        }
        if (tracker.totalCpuRenovations >= 1 && tracker.leakChecked) {
          await saveReloadView(page, send, view);
          completed = true;
          break;
        }
        const current = view.public.players[0];
        const legal = legalSpaces(view);
        // A seed that finished normally without a clean, independently paid
        // renovation is not a success. Try another real deal; the final
        // completed assertion still requires a proof.
        if (view.public.finished) {
          throw new SeedAbort("game finished without an independently paid other-seat renovation");
        }
        if (view.public.round > 13 && tracker.totalCpuRenovations === 0) {
          throw new SeedAbort(`round ${view.public.round} with no other-seat renovation`);
        }
        // Mirror the proven C149 drive shape: renovate the owner's own
        // wooden house early, then keep food up. This leaves clay/wood
        // accumulation to the CPU seats, whose own renovations are then
        // observed through the bundle accounting.
        let action = null;
        if (current.house === "wood") {
          if (current.supply.clay >= 2 && current.supply.reed >= 1 &&
              legal.includes("house_redevelopment")) {
            action = ["house_redevelopment",
              {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}}, -1];
          } else if (current.supply.clay < 2 && legal.includes("clay_pit")) {
            action = ["clay_pit", "None", 0];
          } else if (current.supply.clay < 2 && legal.includes("hollow")) {
            action = ["hollow", "None", 0];
          } else if (current.supply.reed < 1 && legal.includes("reed_bank")) {
            action = ["reed_bank", "None", 0];
          } else if (current.supply.food < 4 && legal.includes("day_laborer")) {
            action = ["day_laborer", "None", 0];
          } else if (current.supply.food < 4 && legal.includes("fishing")) {
            action = ["fishing", "None", 0];
          }
        } else if (current.supply.food < 6) {
          const gain = ["day_laborer", "fishing"].find(space => legal.includes(space));
          if (gain) action = [gain, "None", 0];
        }
        if (!action) {
          const space = pickGather(view, [
            [current.supply.food < 6, ["day_laborer", "fishing"]],
          ]);
          if (!space) throw new SeedAbort(`no safe idle space at round ${view.public.round}`);
          action = [space, "None", 0];
        }
        view = await advance(send, view, action[0], action[1], action[2], tracker, "drive");
        if (action[0] === "house_redevelopment") {
          assert.equal(view.public.players[0].house, "clay",
            "the owner's early renovation really renovated wood -> clay");
        }
      }
    } catch (error) {
      if (!(error instanceof SeedAbort)) throw error;
    }
    if (completed) winningSeed = seed;
  }

  assert.ok(completed, "no 4-player game with a tracked other-seat renovation completed");
  t.diagnostic(`C144 other-seat renovation: driveSeed=${winningSeed} drives=${drives} elapsedMs=${Date.now() - startedAt}`);
  assert.deepEqual(errors, []);
});

test("C144: owner room-only build and own renovation grant nothing (3-player negatives)", {
  timeout: 300000,
}, async t => {
  const {page, errors, send} = await h.openPage(t);
  const cardSet = await h.cardSetFor(send, 3, [CARD]);
  let completed = false;
  let drives = 0;

  for (let seed = 1; seed <= 80 && !completed && drives < 12; seed++) {
    let view = await dealAndPlay3(page, send, cardSet, seed);
    if (!view) continue;
    drives++;
    const tracker = makeTracker();
    const startRooms = roomsOf(view.public.players[0]);
    let roomBuilt = false;
    let ownRenovated = false;
    try {
      for (let step = 0; step < 120 && !completed; step++) {
        if (view.decision || view.harvest) {
          view = (await resolvePauses(send, view)).view;
          continue;
        }
        if (ownRenovated) {
          assert.ok(roomBuilt, "room-only negative observed before own renovation");
          assert.equal(roomsOf(view.public.players[0]), startRooms + 1,
            "exactly the one deliberately built extra room was added by the owner");
          await saveReloadView(page, send, view);
          completed = true;
          break;
        }
        const current = view.public.players[0];
        const legal = legalSpaces(view);
        assert.equal(view.public.finished, false, "game finished during drive");

        if (!roomBuilt) {
          // Ordinary wooden-room charge in this engine (see
          // src/engine/construction.rs tests): 5 wood + 2 reed. Gather to
          // that level; reed_bank take is independently read from the actual pile.
          const cell = roomCell(view);
          if (legal.includes("farm_expansion") && cell >= 0 &&
              current.supply.wood >= 5 && current.supply.reed >= 2) {
            const roomsBefore = roomsOf(current);
            view = await advance(
              send, view, "farm_expansion",
              {Build: {rooms: [cell], stables: []}},
              -2, tracker, "owner room-only build",
            );
            assert.equal(roomsOf(view.public.players[0]), roomsBefore + 1,
              "the room-only build actually built a room");
            assert.equal(view.public.players[0].house, current.house,
              "room-only build does not renovate the house");
            roomBuilt = true;
            continue;
          }
          if (view.public.round >= 13) {
            throw new SeedAbort(`room phase reached round ${view.public.round}`);
          }
          if (current.supply.reed < 2 && legal.includes("reed_bank")) {
            view = await advance(
              send, view, "reed_bank", "None",
              0, tracker, "gather reed for room",
            );
            continue;
          }
          const space = pickGather(view, [
            [current.supply.food < 3, ["day_laborer", "fishing"]],
            [current.supply.wood < 5, ["forest", "copse", "grove"]],
            [current.supply.food < 6, ["day_laborer", "fishing"]],
          ]);
          if (!space) throw new SeedAbort("no gathering space for room phase");
          view = await advance(send, view, space, "None", 0, tracker, "gather for room");
          continue;
        }

        if (view.public.round >= 14) {
          throw new SeedAbort(`own-renovation phase reached round ${view.public.round}`);
        }
        if (legal.includes("house_redevelopment") &&
            current.supply.clay >= roomsOf(current) && current.supply.reed >= 1 &&
            current.house === "wood") {
          view = await advance(
            send, view, "house_redevelopment",
            {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
            -1, tracker, "owner own renovation",
          );
          assert.equal(view.public.players[0].house, "clay",
            "the owner's own renovation really renovated wood -> clay");
          ownRenovated = true;
          continue;
        }
        if (current.supply.reed < 1 && legal.includes("reed_bank")) {
          view = await advance(
            send, view, "reed_bank", "None",
            0, tracker, "gather reed for own renovation",
          );
          continue;
        }
        const space = pickGather(view, [
          [current.supply.food < 6, ["day_laborer", "fishing"]],
          [current.supply.clay < roomsOf(current), ["clay_pit", "hollow"]],
        ]);
        if (!space) throw new SeedAbort("no gathering space for own-renovation phase");
        view = await advance(send, view, space, "None", 0, tracker, "gather clay for own renovation");
      }
    } catch (error) {
      if (!(error instanceof SeedAbort)) throw error;
    }
  }
  assert.ok(completed, "no 3-player game with room-only and own-renovation negatives completed");
  assert.deepEqual(errors, []);
});

test("C144: excluded from the 2-player pool", {
  timeout: 120000,
}, async t => {
  const ctx = await start(t, {players: 2, cardIds: []});
  const {errors} = ctx;
  assert.equal(ctx.view.hand.includes(CARD), false,
    "C144 is not dealt in a 2-player game (spec eligibility 2: no)");
  assert.equal(
    ctx.view.card_definitions.some(card => card.id === CARD), false,
    "C144 is absent from the real 2-player card pool",
  );
  assert.deepEqual(errors, []);
});
