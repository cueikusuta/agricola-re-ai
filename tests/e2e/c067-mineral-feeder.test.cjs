"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "forest", "copse", "grove", "hollow"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

async function nextRound(api, view, choose) {
  const round = view.public.round;
  let current = view;
  for (let step = 0; step < 120 && current.public.round === round; step++) {
    assert.equal(current.decision, null, "no decision interrupts the quiet round");
    if (current.harvest) { current = await finishHarvest(api, current); continue; }
    const action = choose(current);
    assert.ok(action, `no quiet action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(current.public.round > round, "the game advanced to the next round");
  return current;
}

test("C067: Mineral Feeder grants 1 grain at the start of a no-harvest round with a sheep in a pasture", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C067", {food: 20, wood: 8, reed: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C067", "E2E_SETUP_C067"],
    definitions: {E2E_SETUP_C067: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C067");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C067");
  assert.ok(view.public.players[0].played_cards.includes("C067"));

  view = await driveUntil(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a one-cell pasture was built");

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.public.animal_accumulations?.sheep_market ?? 0) >= 1, quietPick, 400);
  const sheep = view.public.animal_accumulations.sheep_market;
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {
      animal: "sheep", to_pastures: [[0, 1]], to_stables: [], pet: false,
      cook: 0, discard: sheep - 1, to_cards: [],
    }},
  });
  assert.equal(view.public.players[0].pastures[0].quantity, 1, "one sheep is in the pasture");

  let sawGain = false;
  for (let round = 0; round < 4; round++) {
    const grainBefore = view.public.players[0].supply.grain;
    const currentRound = view.public.round;
    view = await nextRound(api, view, quietPick);
    if (HARVEST_ROUNDS.has(view.public.round)) continue;
    if (currentRound >= 1 && !HARVEST_ROUNDS.has(currentRound)) {
      // The grain is collected at the start of the new no-harvest round.
    }
    assert.equal(view.public.players[0].supply.grain, grainBefore + 1,
      `C067 grants 1 grain at the start of round ${view.public.round}`);
    sawGain = true;
    break;
  }
  assert.equal(sawGain, true, "a no-harvest round start was reached with sheep in the pasture");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C067"));
    assert.equal(loaded.public.players[0].pastures[0].quantity, 1);
  });
  assert.deepEqual(errors, []);
});
