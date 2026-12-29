"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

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
  const before = view.public.players[0];
  const fieldBefore = before.farm.filter(c => c.tile?.Field?.crop === "vegetable")
    .map(c => c.tile.Field.remaining);
  const vegetableBefore = before.supply.vegetable;
  view = await playMinor(ctx, "A070");
  assert.ok(view.public.players[0].played_cards.includes("A070"));
  assert.ok(view.decision,
    "A070 must present the optional lift decision before moving a vegetable out of a field");
  const after = view.public.players[0];
  assert.deepEqual(
    after.farm.filter(c => c.tile?.Field?.crop === "vegetable").map(c => c.tile.Field.remaining),
    fieldBefore,
    "no vegetable moves before the owner accepts the optional lift",
  );
  assert.equal(after.supply.vegetable, vegetableBefore, "the supply does not gain a vegetable without a choice");
});
