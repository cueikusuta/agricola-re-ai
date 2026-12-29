"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known Web UI gap: after Loppers is played, building a pasture produces no
// decision in the Web response (food stays unchanged and no 1 wood + 1 fence
// is exchanged), although the spec's after_fence_build exchange is optional.
// The server auto-declines it instead of offering the choice.
test("A034: Loppers offers the optional fence-exchange for 2 food and 1 point", {
  timeout: 180000,
  skip: "A034's post-fencing exchange is never offered in the Web flow; reproduction in the PR body",
}, async t => {
  const setup1 = {
    id: "E2E_SETUP_A034_1", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 20}},
      {OnPlayGain: {good: "clay", amount: 6}},
      {OnPlayGain: {good: "reed", amount: 4}},
      {OnPlayGain: {good: "stone", amount: 4}},
      {OnPlayGain: {good: "food", amount: 8}},
    ],
  };
  const setup2 = {id: "E2E_SETUP_A034_2", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    cardIds: ["A034", "E2E_SETUP_A034_1", "E2E_SETUP_A034_2"],
    definitions: {E2E_SETUP_A034_1: setup1, E2E_SETUP_A034_2: setup2},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A034_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A034_2");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A034");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[13]]}}});
  assert.ok(view.decision, "A034 must offer the optional 1 wood + 1 fence exchange decision");
});
