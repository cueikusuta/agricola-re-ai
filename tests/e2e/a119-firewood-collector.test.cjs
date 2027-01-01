"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A119: Firewood Collector grants 1 wood after Farmland and Grain Seeds", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A119", {food: 12});
  const ctx = await start(t, {cardIds: ["A119", "E2E_SETUP_A119"], definitions: {E2E_SETUP_A119: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A119");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A119");
  assert.ok(view.public.players[0].played_cards.includes("A119"));

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  const woodBeforeFarmland = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.equal(view.public.players[0].supply.wood, woodBeforeFarmland + 1,
    "using Farmland grants 1 wood");

  view = await drive(api, view, v => v.legal.includes("grain_seeds") && !v.decision, v => idleAction(v));
  const woodBeforeSeeds = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.supply.wood, woodBeforeSeeds + 1,
    "using Grain Seeds grants 1 wood");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.ok(loaded.public.players[0].played_cards.includes("A119"));
  });
  assert.deepEqual(errors, []);
});
