"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A063: Dutch Windmill grants 3 extra food when baking bread in the round right after a harvest", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A063", {wood: 6, clay: 4, stone: 4, food: 16, grain: 2});
  const ctx = await start(t, {cardIds: ["A063", "E2E_SETUP_A063"], definitions: {E2E_SETUP_A063: setup}});
  const {errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A063");
  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A063");
  const played = view.public.players[0];
  assert.ok(played.played_cards.includes("A063"));
  assert.equal(played.card_points, 2, "A063 is worth 2 points");

  view = await drive(api, view,
    v => v.public.round === 5 && v.legal.includes("grain_utilization") && !v.decision,
    v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  assert.equal(before.supply.grain >= 1, true, "grain is available for baking");
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [], baking: [{improvement: "fireplace2", grain: 1}]}},
  });
  const after = view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain was baked");
  assert.equal(after.supply.food, before.supply.food + 5,
    "Fireplace2 bakes 1 grain for 2 food and A063 adds 3 food");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.ok(loaded.public.players[0].played_cards.includes("A063"));
  });
  assert.deepEqual(errors, []);
});
