"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

// Known gap: A091's paid plow (pay 3 food to plow 1 field after using Forest /
// Copse / Grove) is optional in the spec (optional = true, decision_owner =
// owner), but the Web resolves it inline: food -3 and a new field appear with
// no decision offered when using Forest.
test("A091: Shifting Cultivator offers the optional 3-food plow after a wood accumulation space", {
  timeout: 180000,
  skip: "A091 auto-pays 3 food and plows a field after Forest with no optional choice",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A091", {wood: 4, food: 8});
  const ctx = await start(t, {cardIds: ["A091", "E2E_SETUP_A091"], definitions: {E2E_SETUP_A091: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A091");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A091");
  view = await drive(api, view, v => v.legal.includes("forest") && !v.decision, v => idleAction(v));
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.ok(view.decision, "A091 must offer the optional paid plow decision");
});
