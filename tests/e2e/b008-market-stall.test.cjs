"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("B008: Market Stall exchanges 1 grain into 1 vegetable", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B008", {grain: 1});
  const ctx = await prepare(t, ["B008", setup], ["B008", "E2E_SETUP_B008"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_B008");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B008");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.grain, before.supply.grain - 1, "1 grain cost");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "1 vegetable received");
  assert.equal(after.played_cards.includes("B008"), false, "passes to the left neighbour");
  assert.deepEqual(errors, []);
});
