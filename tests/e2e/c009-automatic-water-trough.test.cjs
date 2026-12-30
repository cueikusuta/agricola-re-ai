"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, emptyCells, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C009: Automatic Water Trough lets the owner buy an animal on play for 0/1/2 food", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C009", {food: 20, wood: 12});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C009", "E2E_SETUP_C009"],
    definitions: {E2E_SETUP_C009: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C009");
  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("fencing") && v.public.players[0].supply.wood >= 4 &&
      emptyCells(v.public.players[0]).length > 0, 400);
  const cell = emptyCells(view.public.players[0])[0];
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[cell]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "a pasture is ready to hold the bought animal");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 400);
  const before = view.public.players[0];
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("C009");
  const choice = page.locator("#coopPayment");
  assert.equal(await choice.count(), 1, "the Web offers C009's printed purchase options");
  const options = await choice.locator("option").evaluateAll(items => items.map(item => item.value));
  assert.ok(options.includes("0") && options.includes("1"));
  assert.equal(await choice.inputValue(), "", "the player must choose explicitly");
  await choice.selectOption("1");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(animalCount(after, "sheep"), animalCount(before, "sheep") + 1,
    "the 0-food sheep purchase is applied");
  assert.equal(after.supply.food, before.supply.food, "the sheep costs 0 food");
  assert.equal(after.supply.wood, before.supply.wood - 1, "C009 costs 1 wood");
  await saveReload(ctx, loaded => {
    assert.equal(animalCount(loaded.public.players[0], "sheep"), animalCount(after, "sheep"));
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
