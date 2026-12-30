"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

// Known Web gap: B150's combined turn (use Farm Expansion or Major Improvement,
// pay 1 food, move the same person to the other space) has no Web affordance;
// the engine submits it only through the wrapped ConstructionPayment action.
test("B150: Large-Scale Farmer offers moving the same worker to the other space for 1 food", {
  timeout: 360000,
  todo: "B150 has no Web action or choice for the combined two-space turn",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B150", {food: 25, wood: 8, reed: 4});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B150", "E2E_SETUP_B150"],
    definitions: {E2E_SETUP_B150: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B150");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B150");
  assert.ok(view.public.players[0].played_cards.includes("B150"));
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  const cell = view.public.players[0].farm.findIndex(item => item.tile === "Empty");
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [], stables: [cell]}},
  });
  assert.ok(view.decision?.source_card === "B150" || view.legal.includes("major_improvement"),
    "B150 must offer paying 1 food to use Major Improvement with the same worker");
  assert.deepEqual(errors, []);
});
