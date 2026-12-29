"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A082's after-worker take is optional in the spec (optional = true,
// decision_owner = owner). In Web, using Day Laborer with >=4 clay on the Clay
// Pit removes 1 clay automatically with no decision offered.
test("A082: Work Certificate offers the optional building-resource take after an action space", {
  timeout: 180000,
  skip: "A082 auto-takes 1 building resource from an accumulation space with no optional choice",
}, async t => {
  const minor = {id: "E2E_EXTRA_O", kind: "occupation", cost: [], points: 0, effects: []};
  const setup = setupOccupation("E2E_SETUP_A082", {food: 8});
  const ctx = await start(t, {
    cardIds: ["A082", "E2E_SETUP_A082"],
    definitions: {E2E_SETUP_A082: setup, E2E_EXTRA_O: minor},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A082");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A082");
  assert.ok(view.public.players[0].played_cards.includes("A082"));
  view = await drive(api, view, v => v.legal.includes("day_laborer") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.ok(view.decision, "A082 must offer the optional building-resource take decision");
});
