"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {growSecondWorker} = require("./support/verify-batch10.cjs");

test("B062: Pitchfork adds 3 food when using Grain Seeds while a worker is on Farmland", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B062", {wood: 8, clay: 4, reed: 6, food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B062", "E2E_SETUP_B062"],
    definitions: {E2E_SETUP_B062: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B062");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 && !v.decision, safe);
  const before = view.public.players[0].supply;
  view = await playMinor(ctx, "B062");
  assert.ok(view.public.players[0].played_cards.includes("B062"));
  assert.equal(view.public.players[0].supply.wood, before.wood - 1, "1 wood cost");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.legal.includes("grain_seeds") &&
      v.public.workers_placed[0] === 0 && !v.decision, safe);
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.equal(view.public.workers_placed[0], 1, "the first worker plowed a field");

  const foodBefore = view.public.players[0].supply.food;
  const grainBefore = view.public.players[0].supply.grain;
  await ctx.reload();
  await ctx.openSpace("grain_seeds");
  const sown = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(sown.ok, true, sown.text);
  const after = sown.view.public.players[0];
  assert.equal(after.supply.grain, grainBefore + 1, "Grain Seeds gives its normal 1 grain");
  assert.equal(after.supply.food, foodBefore + 3, "Pitchfork adds 3 food");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.ok(loaded.public.players[0].played_cards.includes("B062"));
  });
  assert.deepEqual(errors, []);
});
