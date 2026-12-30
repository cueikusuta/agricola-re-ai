"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

// Known Web gap: using Resource Market with B156 in play returns an engine
// pause ("action paused on a pending decision") that the Web play handler
// cannot represent, so the action fails instead of offering clay or grain.
test("B156: Storehouse Keeper offers clay or grain after Resource Market", {
  timeout: 300000,
  todo: "Using Resource Market with B156 fails with an unrepresentable pending decision",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B156", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B156", "E2E_SETUP_B156"],
    definitions: {E2E_SETUP_B156: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B156");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B156");
  assert.ok(view.public.players[0].played_cards.includes("B156"));
  view = await driveUntil(api, view,
    v => v.legal.includes("resource_market") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const response = await api("/api/play", {space: "resource_market", detail: "None"});
  assert.ok(response.decision || response.public.players[0].supply.clay > 0 ||
    response.public.players[0].supply.grain > 0,
    "Resource Market with B156 must complete or offer the clay/grain choice");
  assert.deepEqual(errors, []);
});
