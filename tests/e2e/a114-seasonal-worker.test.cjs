"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: from round 6 A114 lets the owner take 1 vegetable instead of
// 1 grain on Day Laborer. In the browser the Day Laborer form has no choice
// (its detail is always None) and using it in round 6+ automatically adds
// 1 grain, 0 vegetables, with no pending decision. Enable once the
// grain/vegetable choice is presented.
test("A114: Seasonal Worker offers the round-6 Day Laborer grain/vegetable choice", {
  timeout: 180000,
  skip: "A114 always auto-grants 1 grain on Day Laborer with no vegetable choice in the browser; reproduction in the PR body",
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
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  const after = view.public.players[0].supply;
  assert.ok(view.decision || after.vegetable === before.vegetable + 1,
    "The browser must let A114 take 1 vegetable instead of 1 grain from round 6");
});
