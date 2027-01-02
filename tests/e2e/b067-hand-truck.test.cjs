"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {growSecondWorker} = require("./support/verify-batch10.cjs");

test("B067: Hand Truck gains 1 grain per worker on an accumulation space before baking", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B067", {wood: 8, clay: 4, reed: 6, stone: 4, food: 30, grain: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B067", "E2E_SETUP_B067"],
    definitions: {E2E_SETUP_B067: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B067");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"), "an oven enables baking");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  view = await playMinor(ctx, "B067");
  assert.ok(view.public.players[0].played_cards.includes("B067"));

  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.public.round >= 5 && v.legal.includes("forest") && v.legal.includes("grain_utilization") &&
      v.public.workers_placed[0] === 0 && !v.decision && v.public.players[0].supply.grain >= 1,
    safe, 500);
  view = await api("/api/play", {space: "forest", detail: "None"});
  const before = view.public.players[0].supply;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [], baking: [{improvement: "fireplace2", grain: 1}]}},
  });
  const after = view.public.players[0].supply;
  assert.equal(after.food, before.food + 2, "Fireplace2 bakes the grain for 2 food");
  assert.equal(after.grain, before.grain,
    "Hand Truck grants 1 grain for the worker on Forest, offsetting the grain baked");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B067"));
    assert.equal(loaded.public.players[0].supply.grain, after.grain);
  });
  assert.deepEqual(errors, []);
});
