"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("B016: Mining Hammer immediately gains 1 food when played", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B016", {wood: 1});
  const ctx = await prepare(t, ["B016", setup], ["B016", "E2E_SETUP_B016"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_B016");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B016");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.food, before.supply.food + 1, "immediate 1 food");
  assert.ok(after.played_cards.includes("B016"));
  assert.deepEqual(errors, []);
});
