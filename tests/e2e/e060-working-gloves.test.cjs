"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Web failure: the +1 food on play works, but the printed occupation-cost
// substitution (up to 2 food for 1 building resource) has no path in the Web
// UI. The Lessons editor only sends PlayOccupation without
// WithCostSubstitution, so the substitution option is never shown.
test("E060: Working Gloves substitutes 1 building resource for up to 2 food of an occupation cost", {
  timeout: 120000,
}, async t => {
  const firstSetup = setupOccupation("E2E_SETUP_E060_A", {wood: 1});
  const secondSetup = setupOccupation("E2E_SETUP_E060_B", {});
  const ctx = await prepare(t, ["E060", firstSetup, secondSetup],
    ["E060", "E2E_SETUP_E060_A", "E2E_SETUP_E060_B"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E060");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = await advanceUntil(api, played.view, v => v.legal.includes("lessons") && !v.decision);
  view = await playOccupation(api, page, ctx, "E2E_SETUP_E060_A");
  view = await advanceUntil(api, view, v =>
    v.public.round >= 2 && v.legal.includes("lessons") && !v.decision);
  await reload();
  await ctx.openSpace("lessons");
  await page.locator("#occupation").selectOption("E2E_SETUP_E060_B");
  const controls = await page.locator("#fields input, #fields select, #fields checkbox").count();
  assert.ok(controls > 1, "a payment option for the occupation cost is offered");
  await page.locator("#occupationTender").selectOption("wood");
  const before = view.public.players[0].supply;
  const paid = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(paid.ok, true, paid.text);
  const after = paid.view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 1);
  assert.equal(after.food, before.food);
  assert.deepEqual(errors, []);
});
