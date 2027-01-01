"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A028: Forest School lets wood substitute for food in an occupation cost", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A028", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 8}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
    ],
  };
  const foodOcc = {id: "E2E_FOOD_OCC", kind: "occupation", cost: [["food", 3]], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A028", "E2E_SETUP_A028", "E2E_FOOD_OCC"],
    definitions: {E2E_SETUP_A028: setup, E2E_FOOD_OCC: foodOcc},
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A028");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A028");
  assert.ok(view.public.players[0].played_cards.includes("A028"));
  assert.equal(view.public.players[0].supply.wood, 7, "1 wood + 1 clay A028 cost");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  assert.equal(before.supply.food, 2);
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_FOOD_OCC");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.ok(after.played_cards.includes("E2E_FOOD_OCC"));
  assert.equal(after.supply.food, 0, "the occupation fee consumed the 2 food on hand");
  assert.equal(after.supply.wood, before.supply.wood - 2,
    "the remaining 2 points of the 4-food fee were paid with 1-for-1 wood");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.supply.food, after.supply.food);
    assert.equal(restored.supply.wood, after.supply.wood);
    assert.ok(restored.played_cards.includes("E2E_FOOD_OCC"));
  });
  assert.deepEqual(errors, []);
});
