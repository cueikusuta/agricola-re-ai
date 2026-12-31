"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A041: Vegetable Slicer gains 2 wood and 1 vegetable when a Fireplace is upgraded to a Cooking Hearth", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A041", {wood: 4, clay: 8, food: 4});
  const ctx = await start(t, {cardIds: ["A041", "E2E_SETUP_A041"], definitions: {E2E_SETUP_A041: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A041");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A041");
  assert.ok(view.public.players[0].played_cards.includes("A041"));
  assert.equal(view.public.players[0].supply.wood, 3, "A041 costs 1 wood");

  view = await drive(api, view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  await reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("fireplace2");
  const bought = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  assert.ok(bought.view.public.players[0].improvements.includes("fireplace2"));
  const afterFireplace = bought.view.public.players[0];
  assert.equal(afterFireplace.supply.wood, 3, "buying a Fireplace is not an upgrade");
  assert.equal(afterFireplace.supply.vegetable, 0);

  view = await drive(api, bought.view, v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  await reload();
  await ctx.openSpace("major_improvement");
  await page.locator("#buyKind").selectOption("major");
  await page.locator("#buy").selectOption("hearth4");
  const upgraded = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(upgraded.ok, true, upgraded.text);
  const after = upgraded.view.public.players[0];
  assert.ok(after.improvements.includes("hearth4"), "Cooking Hearth is owned");
  assert.equal(after.improvements.includes("fireplace2"), false, "Fireplace was exchanged");
  assert.equal(after.supply.wood, afterFireplace.supply.wood + 2, "upgrade grants 2 wood");
  assert.equal(after.supply.vegetable, afterFireplace.supply.vegetable + 1, "upgrade grants 1 vegetable");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.supply.wood, after.supply.wood);
    assert.equal(restored.supply.vegetable, after.supply.vegetable);
    assert.ok(restored.improvements.includes("hearth4"));
  });
  assert.deepEqual(errors, []);
});
