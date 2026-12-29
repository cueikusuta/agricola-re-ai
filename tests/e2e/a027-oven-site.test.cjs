"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: the spec marks the Oven Site build (on_play: other
// build_improvement) optional: true, but after A027 is played the Web response
// carries no decision and the engine immediately builds Clay Oven for 1 clay
// and 1 stone (wood +2, clay -1, stone -1, improvements gains clay_oven).
// Enable this test once the optional build choice is offered.
test("A027: Oven Site offers the optional Clay/Stone Oven build for 1 clay and 1 stone", {
  timeout: 180000,
  skip: "A027 auto-builds Clay Oven without offering the optional choice; reproduction in the PR body",
}, async t => {
  const setup = {
    id: "E2E_SETUP_A027", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 5}},
      {OnPlayGain: {good: "clay", amount: 12}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 6}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A027", "E2E_SETUP_A027"], definitions: {E2E_SETUP_A027: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A027");
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play",
    {space: "major_improvement", detail: {Buy: {improvement: "fireplace2", instant_bake: 0}}});
  view = await drive(api, view,
    v => v.legal.includes("major_improvement") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {BuyWithMode: {improvement: "hearth4", instant_baking: [], mode: "Pay"}},
  });
  assert.deepEqual(view.public.players[0].improvements, ["fireplace2", "hearth4"]);
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A027");
  assert.ok(view.decision, "A027 must offer the optional oven build decision");
});
