"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A126: Master Workman gains clay/reed/stone before the slot 2-4 action spaces", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A126", {wood: 10, food: 16, clay: 4, grain: 2});
  const ctx = await start(t, {cardIds: ["A126", "E2E_SETUP_A126"], definitions: {E2E_SETUP_A126: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A126");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  view = await playOccupation(ctx, "A126");
  assert.ok(view.public.players[0].played_cards.includes("A126"));
  assert.equal(view.public.revealed[1], "major_improvement", "slot 2 is Major Improvement");

  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  const clayBefore = view.public.players[0].supply.clay;
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  assert.equal(view.public.players[0].supply.clay, clayBefore + 1 - 2,
    "using slot 2 Major Improvement grants 1 clay before paying the 2-clay cost");

  view = await drive(api, view, v => v.legal.includes("fencing") && !v.decision, v => idleAction(v));
  assert.equal(view.public.revealed[2], "fencing", "slot 3 is Fencing");
  const reedBefore = view.public.players[0].supply.reed;
  const woodBefore = view.public.players[0].supply.wood;
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[cell]]}}});
  const after = view.public.players[0];
  assert.equal(after.supply.reed, reedBefore + 1, "using slot 3 Fencing grants 1 reed before the action");
  assert.equal(after.supply.wood, woodBefore - 4, "the 4 fence pieces are paid normally");

  view = await drive(api, view, v => v.legal.includes("grain_utilization") && !v.decision, v => idleAction(v));
  assert.equal(view.public.revealed[3], "grain_utilization", "slot 4 is Grain Utilization");
  const stoneBefore = view.public.players[0].supply.stone;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [], baking: [{improvement: "fireplace2", grain: 1}]}},
  });
  const slot4 = view.public.players[0];
  assert.equal(slot4.supply.stone, stoneBefore + 1,
    "using slot 4 Grain Utilization grants 1 stone before the action");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.reed, after.supply.reed);
    assert.equal(loaded.public.players[0].supply.stone, slot4.supply.stone);
    assert.ok(loaded.public.players[0].played_cards.includes("A126"));
  });
  assert.deepEqual(errors, []);
});
