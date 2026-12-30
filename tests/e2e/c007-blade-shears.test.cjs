"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCells, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C007: Blade Shears offers the flat 3 food or 1 food per sheep choice", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C007", {food: 20, wood: 12});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C007", "E2E_SETUP_C007"],
    definitions: {E2E_SETUP_C007: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C007");
  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("fencing") && v.public.players[0].supply.wood >= 4 &&
      emptyCells(v.public.players[0]).length > 0, 400);
  const cell = emptyCells(view.public.players[0])[0];
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[cell]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "the prerequisite pasture exists");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 400);
  const before = view.public.players[0];
  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("C007");
  const choice = page.locator("#coopPayment");
  assert.equal(await choice.count(), 1, "the Web offers C007's printed choice");
  const options = await choice.locator("option").evaluateAll(items => items.map(item => item.value));
  assert.ok(options.includes("0") && options.includes("1"));
  assert.equal(await choice.inputValue(), "", "the player must choose explicitly");
  await choice.selectOption("0");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 3,
    "choosing 3 food gains 3 food");
  assert.equal(after.supply.wood, before.supply.wood - 1, "C007 costs 1 wood");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
