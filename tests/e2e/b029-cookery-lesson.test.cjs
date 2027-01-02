"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  buyMajorViaUi, drive, idleAction, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B029: Cookery Lesson awards 1 bonus point when Lessons and a cooking improvement are used in the same turn", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B029", {clay: 2, food: 4, vegetable: 2});
  const hand = {id: "E2E_HAND_B029", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["B029", "E2E_SETUP_B029", "E2E_HAND_B029"],
    definitions: {E2E_SETUP_B029: setup, E2E_HAND_B029: hand},
  });
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B029");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B029");
  assert.ok(view.public.players[0].played_cards.includes("B029"));
  assert.equal(view.public.players[0].supply.food, 4, "2 food printed cost from the starting 6");

  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v), 120);
  view = await buyMajorViaUi(ctx, "fireplace2");
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));

  const beforeCook = view.public.players[0].supply;
  await ctx.reload();
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption("ConvertCrop");
  await page.locator("#good").selectOption("vegetable");
  await page.locator("#quantity").fill("1");
  const cooked = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(cooked.ok, true, cooked.text);
  const afterCook = cooked.view.public.players[0].supply;
  assert.equal(afterCook.food, beforeCook.food + 2, "a vegetable is cooked for 2 food through the Fireplace");
  assert.equal(afterCook.vegetable, beforeCook.vegetable - 1);
  assert.equal(cooked.view.public.players[0].bonus_points ?? 0, 0, "cooking alone does not award the point");

  await ctx.reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_HAND_B029");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.bonus_points, 1, "using Lessons after the cooking improvement in the same turn awards 1 bonus point");
  assert.equal(played.view.standings.scores[0].categories.bonus_points, 1);
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].bonus_points, 1);
  });
  assert.deepEqual(errors, []);
});
