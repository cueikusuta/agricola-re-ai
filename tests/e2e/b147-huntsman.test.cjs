"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietExcept, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

// Known Web gap: the optional grain-for-boar exchange never opens after a wood
// accumulation space use. The action resolves with decision null (declined),
// so the Web gives no way to accept the printed exchange.
test("B147: Huntsman offers paying 1 grain for 1 boar after a wood accumulation use", {
  timeout: 300000,
  todo: "B147 resolves with decision null and never offers the optional 1 grain to 1 boar exchange",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B147", {food: 20, grain: 2});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B147", "E2E_SETUP_B147"],
    definitions: {E2E_SETUP_B147: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B147");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept());
  view = await playOccupation(ctx, "B147");
  assert.ok(view.public.players[0].played_cards.includes("B147"));
  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept(["forest"]), 400);
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.ok(view.decision, "B147 must offer the optional grain-for-boar exchange");
  assert.equal(view.decision.source_card, "B147");
  assert.deepEqual(errors, []);
});
