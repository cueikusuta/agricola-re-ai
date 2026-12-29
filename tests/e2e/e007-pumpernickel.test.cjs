"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("E007: Pumpernickel costs 1 grain, gains 4 food and passes to the left neighbour", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E007", {grain: 1});
  const ctx = await prepare(t, ["E007", setup], ["E007", "E2E_SETUP_E007"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E007");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E007");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain cost");
  assert.equal(after.supply.food, before.supply.food + 4, "immediate 4 food");
  assert.equal(after.played_cards.includes("E007"), false, "E007 passes to the left neighbour");
  assert.equal(played.view.hand.includes("E007"), false, "E007 leaves the owner's hand");
  assert.deepEqual(errors, []);
});
