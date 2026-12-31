"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A105: Barrow Pusher grants 1 clay and 1 food for gaining a field", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A105", {food: 8});
  const ctx = await start(t, {cardIds: ["A105", "E2E_SETUP_A105"], definitions: {E2E_SETUP_A105: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A105");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A105");
  assert.ok(view.public.players[0].played_cards.includes("A105"));

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  const before = view.public.players[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay + 1, "gaining a field grants 1 clay");
  assert.equal(after.supply.food, before.supply.food + 1, "gaining a field grants 1 food");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
