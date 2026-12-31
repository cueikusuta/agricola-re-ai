"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E115 種の下僕 (Seed Servant): after using Grain Seeds gain an optional
// Bake Bread action; after using Vegetable Seeds gain an optional Sow action.
test("E115: Grain Seeds opens the optional Bake Bread grant in the Web form", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E115", "E2E_SETUP_E115"],
    definitions: {E2E_SETUP_E115: richOccupation("E2E_SETUP_E115")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E115", "E115");
  view = await driveQuiet(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 && !v.harvest &&
      v.hand.includes("E115") && v.public.workers_placed[0] < v.public.work_quota[0]);
  view = await playOccupation(ctx, "E115");
  assert.ok(view.public.players[0].played_cards.includes("E115"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("grain_seeds") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  await ctx.reload();
  await ctx.openSpace("grain_seeds");
  const grainBefore = view.public.players[0].supply.grain;
  const foodBefore = view.public.players[0].supply.food;
  const used = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  assert.equal(used.view.decision?.type, "registered_bake_grant");
  assert.equal(used.view.decision.source_card, "E115");
  await ctx.page.reload();
  await ctx.page.waitForFunction(() => state?.decision?.source_card === "E115" && !busy);
  await ctx.page.locator("#actions").getByRole("button", {name: "使う窯を選ぶ"}).click();
  await ctx.page.locator("#typedBake0").fill("1");
  const baked = await ctx.uiPost("/api/decision", () => ctx.page.locator("#confirm").click());
  assert.equal(baked.ok, true, baked.text);
  const after = baked.view.public.players[0];
  assert.equal(after.supply.grain, grainBefore, "grain_seeds added 1 grain and the granted bake consumed 1");
  assert.equal(after.supply.food, foodBefore + 2, "the granted bake turns 1 grain into 2 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E115"));
    assert.equal(loaded.public.players[0].supply.food, foodBefore + 2);
  });
  assert.deepEqual(errors, []);
});
