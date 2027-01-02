"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A088: Hedge Keeper discounts the first 3 fence pieces of a fence action", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A088", {wood: 10, food: 8});
  const ctx = await start(t, {cardIds: ["A088", "E2E_SETUP_A088"], definitions: {E2E_SETUP_A088: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A088");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A088");
  assert.ok(view.public.players[0].played_cards.includes("A088"));

  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v));
  const woodBefore = view.public.players[0].supply.wood;
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[cell]]}}});
  const after = view.public.players[0];
  assert.equal(after.fences.length, 4, "a single-space pasture uses 4 fence pieces");
  assert.equal(after.supply.wood, woodBefore - 1,
    "4 fence pieces cost only 1 wood because the first 3 are free");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.ok(loaded.public.players[0].played_cards.includes("A088"));
  });
  assert.deepEqual(errors, []);
});
