"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const NON_FOOD = ["clay_pit", "reed_bank", "forest", "copse", "grove"];

test("A053: Claypipe grants 2 food at returning home when 7+ building resources were gained in the work phase", {
  timeout: 180000,
}, async t => {
  const setup1 = setupOccupation("E2E_SETUP_A053_1", {clay: 1, food: 4});
  const setup2 = setupOccupation("E2E_SETUP_A053_2", {wood: 8});
  const ctx = await start(t, {
    cardIds: ["A053", "E2E_SETUP_A053_1", "E2E_SETUP_A053_2"],
    definitions: {E2E_SETUP_A053_1: setup1, E2E_SETUP_A053_2: setup2},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A053_1");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A053");
  assert.ok(view.public.players[0].played_cards.includes("A053"));

  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  const woodBefore = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "E2E_SETUP_A053_2");
  const atPlay = view.public.players[0];
  assert.equal(atPlay.supply.wood, woodBefore + 8, "8 wood were gained in the work phase");
  assert.equal(atPlay.supply.food, foodBefore - 1, "the occupation play fee was paid");
  view = await drive(api, view, v => v.public.round > round, v => {
    const space = NON_FOOD.find(id => v.legal.includes(id));
    assert.ok(space, `no non-food action at round ${v.public.round}`);
    return [space, "None"];
  });
  const after = view.public.players[0];
  assert.equal(after.supply.food, foodBefore - 1 + 2,
    "A053 pays 2 food at the end of the round's work phase");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].supply.wood, atPlay.supply.wood + (after.supply.wood - atPlay.supply.wood));
  });
  assert.deepEqual(errors, []);
});
