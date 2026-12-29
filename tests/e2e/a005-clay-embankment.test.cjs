"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A005: pay 1 food and gain floor(clay / 2) clay", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A005", {food: 2, clay: 4});
  const ctx = await prepare(t, ["A005", setup], ["A005", "E2E_SETUP_A005"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A005");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A005");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "the 1 food cost is paid");
  assert.equal(after.supply.clay, before.supply.clay + 2, "4 clay in supply yields 2 clay");
  assert.equal(after.played_cards.includes("A005"), false, "A005 passes to the left neighbour");
  assert.deepEqual(errors, []);
});
