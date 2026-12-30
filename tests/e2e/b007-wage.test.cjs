"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare} = require("./support/verify.cjs");

test("B007: Wage immediately gains 2 food and passes to the left neighbour", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["B007"], ["B007"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const current = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = current.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("B007");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 2, "immediate 2 food");
  assert.equal(after.played_cards.includes("B007"), false, "passes to the left neighbour");
  assert.deepEqual(errors, []);
});
