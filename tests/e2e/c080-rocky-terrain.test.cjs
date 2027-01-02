"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick, emptyCell,
  fieldCount,
} = require("./support/verify-batch16.cjs");

test("C080: Rocky Terrain offers to buy 1 stone for 1 food after plowing a field", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C080", {food: 20, stone: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C080", "E2E_SETUP_C080"],
    definitions: {E2E_SETUP_C080: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C080");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C080");
  assert.ok(view.public.players[0].played_cards.includes("C080"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const foodBefore = view.public.players[0].supply.food;
  const stoneBefore = view.public.players[0].supply.stone;
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: emptyCell(view)}}});
  assert.equal(view.decision?.type, "c080_purchase",
    "C080 offers the optional food-for-stone purchase after a field is plowed");

  await ctx.reload();
  const button = page.locator("#actions button").filter({hasText: "石材1"}).first();
  await button.waitFor({state: "visible"});
  const resolved = await ctx.uiPost("/api/decision", () => button.click());
  assert.equal(resolved.ok, true, resolved.text);
  assert.equal(resolved.view.decision, null);
  const owner = resolved.view.public.players[0];
  assert.equal(fieldCount(owner), 1, "the field was plowed");
  assert.equal(owner.supply.food, foodBefore - 1, "C080 charges 1 food");
  assert.equal(owner.supply.stone, stoneBefore + 1, "C080 grants 1 stone");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C080"));
    assert.equal(loaded.public.players[0].supply.stone, stoneBefore + 1);
  });
  assert.deepEqual(errors, []);
});
