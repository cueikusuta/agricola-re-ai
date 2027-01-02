"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {growSecondWorker} = require("./support/verify-batch10.cjs");

test("B064: Mill Wheel adds 2 food to Grain Utilization while Fishing is occupied", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B064", {wood: 8, clay: 4, reed: 6, stone: 4, food: 30, grain: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B064", "E2E_SETUP_B064"],
    definitions: {E2E_SETUP_B064: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B064");
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && !v.decision && !v.harvest, safe);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"), "an oven enables baking");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  view = await playMinor(ctx, "B064");
  assert.ok(view.public.players[0].played_cards.includes("B064"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.public.round >= 5 && v.legal.includes("fishing") && v.legal.includes("grain_utilization") &&
      v.public.workers_placed[0] === 0 && !v.decision && v.public.players[0].supply.grain >= 1,
    safe, 500);
  view = await api("/api/play", {space: "fishing", detail: "None"});
  const before = view.public.players[0].supply;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [], baking: [{improvement: "fireplace2", grain: 1}]}},
  });
  const after = view.public.players[0].supply;
  assert.equal(after.grain, before.grain - 1, "1 grain is baked");
  assert.equal(after.food, before.food + 4,
    "2 from baking the grain + Mill Wheel's extra 2");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B064"));
    assert.equal(loaded.public.players[0].supply.food, after.food);
  });
  assert.deepEqual(errors, []);
});
