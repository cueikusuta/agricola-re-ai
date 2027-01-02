"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A122: Pan Baker grants 2 clay and 1 wood when using Grain Utilization", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A122", {wood: 6, clay: 4, stone: 4, food: 16, grain: 2});
  const ctx = await start(t, {cardIds: ["A122", "E2E_SETUP_A122"], definitions: {E2E_SETUP_A122: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A122");
  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A122");
  assert.ok(view.public.players[0].played_cards.includes("A122"));

  view = await drive(api, view, v => v.legal.includes("grain_utilization") && !v.decision, v => idleAction(v));
  const before = view.public.players[0].supply;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [], baking: [{improvement: "fireplace2", grain: 1}]}},
  });
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.clay + 2, "Grain Utilization grants 2 clay");
  assert.equal(after.supply.wood, before.wood + 1, "Grain Utilization grants 1 wood");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.ok(loaded.public.players[0].played_cards.includes("A122"));
  });
  assert.deepEqual(errors, []);
});
