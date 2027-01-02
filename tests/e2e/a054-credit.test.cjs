"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare} = require("./support/verify.cjs");

test("A054: Credit immediately gains 5 food when played", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["A054"], ["A054"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A054");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 5, "immediate 5 food");
  assert.ok(after.played_cards.includes("A054"));
  assert.deepEqual(errors, []);
});
