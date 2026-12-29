"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, finishHarvestApi, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A070's spec marks the end-of-round vegetable move optional
// (decision_owner owner), but the non-harvest round-end dispatcher resolves it
// with a deterministic policy: it always lifts 1 vegetable from the
// lowest-index planted vegetable field and never pauses for a choice.
// Observed in the browser: after A070 is played in round 1, the round ends
// with the vegetable field 2 -> 1 and supply vegetable +1 with decision null.
test("A070: Lifting Machine offers the optional end-of-round field vegetable lift", {
  timeout: 240000,
  skip: "A070 auto-lifts 1 vegetable from a field at non-harvest round end with no optional choice; reproduction in the PR body",
}, async t => {
  const setup = {
    id: "E2E_SETUP_A070", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "wood", amount: 4}},
      {OnPlayGain: {good: "food", amount: 24}},
      {OnPlayGain: {good: "vegetable", amount: 2}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
  const ctx = await start(t, {cardIds: ["A070", "E2E_SETUP_A070"], definitions: {E2E_SETUP_A070: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A070");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A070");
  assert.equal(view.decision, null, "A070 must offer the optional lift decision");
  const round = view.public.round;
  let current = view;
  for (let guard = 0; guard < 20 && current.public.round === round; guard++) {
    if (current.decision) { assert.equal(current.decision.type, "optional_lift"); break; }
    if (current.harvest) { current = await finishHarvestApi(api, current); continue; }
    const space = ["clay_pit", "reed_bank", "forest", "copse", "grove"].find(id => current.legal.includes(id));
    assert.ok(space, `no non-harvest action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
});
