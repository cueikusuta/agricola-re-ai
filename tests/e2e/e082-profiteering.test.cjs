"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare} = require("./support/verify.cjs");

test("E082: Profiteering immediately gains 1 food when played", {
  timeout: 120000,
}, async t => {
  const ctx = await prepare(t, ["E082"], ["E082"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  const view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E082");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.food, before.supply.food + 1, "immediate 1 food");
  assert.ok(after.played_cards.includes("E082"));
  assert.deepEqual(errors, []);
});
