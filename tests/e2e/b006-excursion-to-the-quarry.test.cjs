"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("B006: Excursion to the Quarry pays 2 food for stone equal to family size", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B006", {food: 3});
  const ctx = await prepare(t, ["B006", setup], ["B006", "E2E_SETUP_B006"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_B006");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B006");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 2, "2 food cost");
  assert.equal(after.supply.stone, before.supply.stone + after.family, "stone equals family size");
  assert.equal(after.played_cards.includes("B006"), false, "passes to the left neighbour");
  assert.deepEqual(errors, []);
});
