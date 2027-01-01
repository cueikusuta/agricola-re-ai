"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A114: Seasonal Worker offers the round-6 Day Laborer grain/vegetable choice", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A114", {food: 12});
  const ctx = await start(t, {cardIds: ["A114", "E2E_SETUP_A114"], definitions: {E2E_SETUP_A114: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A114");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A114");
  view = await drive(api, view, v => v.public.round >= 6 && v.legal.includes("day_laborer") && !v.decision,
    v => idleAction(v));
  const before = view.public.players[0].supply;
  await ctx.reload();
  await ctx.openSpace("day_laborer");
  await ctx.page.locator("#dayLaborerGain").selectOption("vegetable");
  const played = await ctx.uiPost("/api/play", () => ctx.page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0].supply;
  assert.equal(after.vegetable, before.vegetable + 1,
    "The browser must let A114 take 1 vegetable instead of 1 grain from round 6");
  assert.equal(after.grain, before.grain,
    "the round-6 vegetable choice replaces the extra grain");
});
