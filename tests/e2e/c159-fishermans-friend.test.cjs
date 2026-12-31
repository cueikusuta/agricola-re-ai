"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

const SPACE_ORDER = [
  "fishing", "meeting_place", "clay_pit", "reed_bank", "day_laborer", "forest",
  "copse", "grove", "hollow", "resource_market", "grain_seeds", "farmland",
];

function fishingFirst(view) {
  const space = SPACE_ORDER.find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C159: Fisherman's Friend gains the food difference at round start when Traveling Players exceed Fishing", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C159", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C159", "E2E_SETUP_C159"],
    definitions: {E2E_SETUP_C159: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C159");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C159"),
    fishingFirst, 600);
  view = await playOccupation(ctx, "C159");
  assert.ok(view.public.players[0].played_cards.includes("C159"));

  const boundaries = [];
  let lastRound = view.public.round;
  let food = view.public.players[0].supply.food;
  for (let step = 0; step < 400 && !view.public.finished; step++) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    assert.equal(view.decision, null, "no decision interrupts the rounds");
    if (view.public.round !== lastRound) {
      const traveling = view.public.accumulations.traveling_players ?? 0;
      const fishing = view.public.accumulations.fishing ?? 0;
      boundaries.push({round: view.public.round, difference: traveling - fishing,
        delta: view.public.players[0].supply.food - food});
      lastRound = view.public.round;
    }
    food = view.public.players[0].supply.food;
    const action = fishingFirst(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  const matched = boundaries.find(b => b.difference > 0 && b.delta === b.difference);
  assert.ok(matched,
    `a round start with a positive Traveling Players/Fishing difference grants that difference: ${JSON.stringify(boundaries)}`);
  const zero = boundaries.filter(b => b.difference === 0);
  assert.ok(zero.length > 0 && zero.every(b => b.delta <= 0),
    "round starts without a positive difference grant nothing");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C159"));
  });
  assert.deepEqual(errors, []);
});
