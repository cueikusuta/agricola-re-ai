"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("B059: Food Chest played from the minor improvement action gains 2 food", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B059", {wood: 1});
  const ctx = await prepare(t, ["B059", setup], ["B059", "E2E_SETUP_B059"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_B059");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B059");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.food, before.supply.food + 2, "2 food outside the major improvement action");
  assert.ok(after.played_cards.includes("B059"));
  assert.deepEqual(errors, []);
});
