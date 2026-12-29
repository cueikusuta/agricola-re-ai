"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, setupOccupation} = require("./support/verify.cjs");

// Web failure: the +1 food on play works, but the optional post-Day-Laborer
// exchange of 1 building resource for another (PostSpaceBuildingExchanges)
// has no Web route or control; using Day Laborer completes without offering it.
test("E082: Profiteering exchanges 1 building resource for another after Day Laborer", {
  timeout: 120000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E082", {wood: 1});
  const ctx = await prepare(t, ["E082", setup], ["E082", "E2E_SETUP_E082"]);
  const {page, errors, api, reload} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, "E2E_SETUP_E082");
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E082");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = await advanceUntil(api, played.view, v => v.legal.includes("day_laborer") && !v.decision);
  await reload();
  await ctx.openSpace("day_laborer");
  const worked = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(worked.ok, true, worked.text);
  assert.equal(worked.view.decision?.type, "e082_exchange");
  const before = worked.view.public.players[0].supply;
  const exchanged = await ctx.uiPost("/api/decision", () => page.locator("#e082Option_0").click());
  assert.equal(exchanged.ok, true, exchanged.text);
  const after = exchanged.view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 1);
  assert.equal(after.clay, before.clay + 1);
  assert.deepEqual(errors, []);
});
