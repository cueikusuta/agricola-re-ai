"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare} = require("./support/verify.cjs");

test("E008: Farmers Market costs 2 food, gains 1 vegetable and passes to the left neighbour", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E008"], ["E008"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E008");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 2, "2 food cost");
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1, "immediate 1 vegetable");
  assert.equal(after.played_cards.includes("E008"), false, "E008 passes to the left neighbour");
  assert.equal(played.view.hand.includes("E008"), false, "E008 leaves the owner's hand");
  assert.deepEqual(errors, []);
});
