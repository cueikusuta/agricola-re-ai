"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C108: Layabout skips the owner's next harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C108", {food: 3, wood: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C108", "E2E_SETUP_C108"],
    definitions: {E2E_SETUP_C108: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C108");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C108"),
    quietPick, 400);
  view = await playOccupation(ctx, "C108");
  assert.ok(view.public.players[0].played_cards.includes("C108"));

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 300) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "the round reached its harvest");
  const beforeFood = view.public.players[0].supply.food;
  const firstHarvest = await finishHarvest(api, view);
  assert.equal(firstHarvest.public.players[0].supply.food, beforeFood,
    "the skipped harvest requires no food from the owner");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C108"));
    assert.equal(loaded.public.players[0].supply.food, beforeFood);
  });
  assert.deepEqual(errors, []);
});
