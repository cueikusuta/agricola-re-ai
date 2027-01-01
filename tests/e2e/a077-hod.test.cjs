"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

test("A077: Hod immediately gains 1 clay when played", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A077", {wood: 2});
  const ctx = await prepare(t, ["A077", setup], ["A077", "E2E_SETUP_A077"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_A077");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  const before = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A077");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood - 1, "1 wood cost");
  assert.equal(after.supply.clay, before.supply.clay + 1, "immediate 1 clay");
  assert.ok(after.played_cards.includes("A077"));
  assert.deepEqual(errors, []);
});
