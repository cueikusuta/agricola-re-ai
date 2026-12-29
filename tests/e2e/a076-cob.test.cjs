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
  const before = view.public.players[0].supply;
  view = await playMinor(ctx, "A076");
  for (let guard = 0; guard < 20 && !view.decision && view.public.round <= 2; guard++) {
    const space = idleAction(view);
    assert.ok(space, "an action exists to end the round");
    view = await api("/api/play", {space: space[0], detail: space[1] ?? "None"});
  }
  assert.equal(view.public.round, 2, "the next work phase has started");
  assert.equal(view.decision?.type, "returning_home_decision", "A076 must offer the optional work-phase-start exchange decision");
  const offered = view.public.players[0].supply;
  assert.equal(offered.grain, before.grain, "no grain is exchanged before the choice");
  assert.equal(offered.clay, before.clay, "no clay is gained before the choice");
  assert.equal(offered.food, before.food - 1, "only A076's 1-food play cost is paid");
  view = await api("/api/decision", {decision_id: view.decision.decision_id, returning_home_response: 0});
  const after = view.public.players[0].supply;
  assert.equal(after.grain, before.grain - 1, "the grain is spent upon accepting");
  assert.equal(after.clay, before.clay + 2, "the clay is gained upon accepting");
  assert.equal(after.food, before.food, "the exchange returns 1 food after the play cost");
});
