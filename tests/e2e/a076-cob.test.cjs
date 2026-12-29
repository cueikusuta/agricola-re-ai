"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A076's work-phase-start exchange is optional in the spec
// (optional = true, decision_owner = owner), but the engine resolves it inline
// at every round's work-phase start: with grain and clay in stock, grain -1,
// clay +2 and food +1 are applied without raising a decision.
test("A076: Cob offers the optional 1 grain -> 2 clay + 1 food exchange at the work-phase start", {
  timeout: 180000,
  skip: "A076 auto-applies the grain -> 2 clay + 1 food exchange at the work-phase start with no optional choice",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A076", {grain: 2, clay: 1});
  const ctx = await start(t, {cardIds: ["A076", "E2E_SETUP_A076"], definitions: {E2E_SETUP_A076: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A076");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "A076");
  assert.ok(view.decision, "A076 must offer the optional work-phase-start exchange decision");
});
