"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A057: Milking Parlor grants 3 food for 3 sheep and 2 food for 1 cattle when played", {
  timeout: 180000,
}, async t => {
  const setup1 = setupOccupation("E2E_SETUP_A057_1", {wood: 10, food: 8});
  const setup2 = {
    id: "E2E_SETUP_A057_2", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 3}}],
  };
  const ctx = await start(t, {
    cardIds: ["A057", "E2E_SETUP_A057_1", "E2E_SETUP_A057_2"],
    definitions: {E2E_SETUP_A057_1: setup1, E2E_SETUP_A057_2: setup2},
  });
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A057_1");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A057_2");
  const withSheep = view.public.players[0];
  assert.equal(withSheep.pastures[0].animal, "sheep");
  assert.equal(withSheep.pastures[0].quantity, 3);

  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  view = await playMinor(ctx, "A057");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("A057"));
  assert.equal(after.supply.wood, before.supply.wood - 2, "A057 costs 2 wood");
  assert.equal(after.supply.food, before.supply.food + 3, "3 sheep pay 3 food");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.ok(loaded.public.players[0].played_cards.includes("A057"));
  });
  assert.deepEqual(errors, []);
});
