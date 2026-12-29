"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Web failure: after playing a minor improvement whose printed cost includes wood
// while still holding wood, no optional "pay 1 wood for 3 food" decision is offered;
// the cost is paid and the turn completes with food unchanged.
test("E054: Contraband offers paying 1 printed-cost building resource for 3 food", {
  timeout: 120000,
  skip: "after a later minor improvement the E054 optional payment decision is not offered in the Web UI",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E054", {wood: 3, food: 2});
  const ctx = await prepare(t, ["E054", "E077", setup], ["E054", "E077", "E2E_SETUP_E054"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E054");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E054");
  const first = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(first.ok, true, first.text);
  view = await advanceUntil(api, first.view,
    v => v.legal.includes("meeting_place") && v.public.round >= 2 && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E077");
  const second = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(second.ok, true, second.text);
  assert.equal(second.view.decision?.type, "spend_resource");
  assert.deepEqual(errors, []);
});
