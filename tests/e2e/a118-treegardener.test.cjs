"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A118: Treegardener offers the optional 1 food -> 1 wood harvest purchase", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A118", {food: 20});
  const ctx = await start(t, {cardIds: ["A118", "E2E_SETUP_A118"], definitions: {E2E_SETUP_A118: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A118");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A118");
  for (let guard = 0; guard < 120 && !view.harvest; guard++) {
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no legal idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.harvest, "a harvest reaches the feeding phase");
  assert.equal(view.public.players[0].supply.wood, 1, "the fixed 1 wood is granted");
  assert.ok(view.feeding_hints?.a118_wood_buys !== undefined || view.decision,
    "A118's optional food-for-wood purchase must be available in the harvest UI");
});
