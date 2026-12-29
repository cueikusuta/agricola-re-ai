"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A079: Garden Hoe grants 1 clay and 1 stone after sowing a vegetable", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A079", {wood: 6, food: 2, grain: 2, vegetable: 2});
  const ctx = await start(t, {cardIds: ["A079", "E2E_SETUP_A079"], definitions: {E2E_SETUP_A079: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A079");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A079");
  assert.equal(view.public.players[0].supply.wood, 5, "A079 costs 1 wood");

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await drive(api, view, v => v.legal.includes("grain_utilization") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "vegetable", extra: false}], baking: []}},
  });
  const after = view.public.players[0];
  assert.equal(after.farm[cell].tile.Field.crop, "vegetable");
  assert.equal(after.supply.clay, before.supply.clay + 1, "sowing vegetables grants 1 clay");
  assert.equal(after.supply.stone, before.supply.stone + 1, "sowing vegetables grants 1 stone");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
    assert.equal(loaded.public.players[0].supply.stone, after.supply.stone);
  });
  assert.deepEqual(errors, []);
});
