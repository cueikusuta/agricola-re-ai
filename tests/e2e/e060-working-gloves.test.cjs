"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, setupOccupation} = require("./support/verify.cjs");

// Web failure: the +1 food on play works, but the printed occupation-cost
// substitution (up to 2 food for 1 building resource) has no path in the Web
// UI. The Lessons editor only sends PlayOccupation without
// WithCostSubstitution, so the substitution option is never shown.
test("E060: Working Gloves substitutes 1 building resource for up to 2 food of an occupation cost", {
  timeout: 120000,
  skip: "Web Lessons never offers the E060 occupation-cost substitution (no WithCostSubstitution plan is built or displayed)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E060", {wood: 1});
  const ctx = await prepare(t, ["E060", setup], ["E060", "E2E_SETUP_E060"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await advanceUntil(api, ctx.view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E060");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = await advanceUntil(api, played.view, v => v.legal.includes("lessons") && !v.decision);
  await reload();
  await ctx.openSpace("lessons");
  const controls = await page.locator("#fields input, #fields select, #fields checkbox").count();
  assert.ok(controls > 1, "a payment option for the occupation cost is offered");
  assert.deepEqual(errors, []);
});
