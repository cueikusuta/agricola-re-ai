"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

// Known Web gap: the C142 optional bundle creates an
// "after_worker_optional_bundle_gain" decision with a b166_c142_choice
// presentation, but finish_web_followups does not keep it live, so the
// Grain Seeds play returns decision null and the bundle is auto-declined.
test("C142: Market Crier offers 1 grain and 1 vegetable (1 grain to each other player) after Grain Seeds", {
  timeout: 300000,
  todo: "C142 optional bundle offer is auto-declined in the Web",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C142", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C142", "E2E_SETUP_C142"],
    definitions: {E2E_SETUP_C142: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C142");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C142"),
    quietPick, 600);
  view = await playOccupation(ctx, "C142");
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 600);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.decision, "the C142 optional bundle offer is presented");
  assert.equal(view.decision.source_card, "C142");
  assert.equal(view.public.players[0].supply.vegetable - before.vegetable, 0,
    "the bundle is still pending after the base Grain Seeds grain");
  assert.deepEqual(errors, []);
});
