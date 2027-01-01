"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A045: Fire Protection Pond places 1 food on each of the next 6 round spaces when the house is no longer wooden", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A045", {clay: 4, reed: 4, food: 6, wood: 2});
  const ctx = await start(t, {cardIds: ["A045", "E2E_SETUP_A045"], definitions: {E2E_SETUP_A045: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A045");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const foodBefore = view.public.players[0].supply.food;
  view = await playMinor(ctx, "A045");
  assert.equal(view.public.players[0].supply.food, foodBefore - 1, "A045 costs 1 food");
  assert.equal(view.public.players[0].house, "wood", "prerequisite keeps the wooden house");

  view = await drive(api, view,
    v => v.legal.includes("house_redevelopment") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  const round = view.public.round;
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  const after = view.public.players[0];
  assert.equal(after.house, "clay", "the house was renovated to clay");
  const deliveries = after.round_space_deliveries;
  for (const offset of [1, 2, 3, 4, 5, 6]) {
    const target = round + offset;
    if (target > 14) continue;
    assert.ok(deliveries[String(target)], `delivery on round ${target}`);
    assert.equal(deliveries[String(target)][0].card_id, "A045");
    assert.deepEqual(deliveries[String(target)][0].payload, {good: {good: "food", amount: 1}});
  }
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].house, "clay");
    assert.ok(loaded.public.players[0].round_space_deliveries[String(Math.min(round + 2, 14))]);
  });
  assert.deepEqual(errors, []);
});
