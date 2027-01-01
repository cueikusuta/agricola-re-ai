"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B057: Scullery gains 1 food at the start of each round while living in a wood house", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B057", {wood: 3, clay: 3, food: 12});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B057", "E2E_SETUP_B057"],
    definitions: {E2E_SETUP_B057: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B057");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const before = view.public.players[0];
  const playRound = view.public.round;
  assert.equal(before.house, "wood", "the starting house is wooden");
  view = await playMinor(ctx, "B057");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("B057"));
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.clay, before.supply.clay - 1, "1 clay cost");

  view = await driveUntil(api, view, v => v.public.round >= playRound + 1 && !v.decision, safe);
  assert.equal(view.public.players[0].supply.food, before.supply.food + 1,
    "the next round start with a wood house gains 1 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B057"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
