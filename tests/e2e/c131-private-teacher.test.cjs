"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

// Known Web gap: using Grain Seeds while Lessons is occupied creates an
// "after_worker_optional" decision (action "play_occupation_for_food"), but
// the Web's finish_web_followups has no keep-live entry for it, so the offer
// is auto-declined and the play response returns decision null.
test("C131: Private Teacher offers 1 occupation from hand for 1 food when Grain Seeds is used with Lessons occupied", {
  timeout: 300000,
  todo: "C131 optional occupation-for-food offer is auto-declined in the Web",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C131", {food: 30});
  const filler = setupOccupation("E2E_OCC_C131", {food: 1});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C131", "C126", "E2E_SETUP_C131", "E2E_OCC_C131"],
    definitions: {E2E_SETUP_C131: setup, E2E_OCC_C131: filler},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C131");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C131"),
    quietPick, 600);
  view = await playOccupation(ctx, "C131");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("E2E_OCC_C131"),
    quietPick, 600);
  view = await playOccupation(ctx, "E2E_OCC_C131");
  assert.ok(view.legal.includes("grain_seeds"), "Grain Seeds is still free after Lessons is occupied");
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.ok(view.decision, "the C131 optional occupation offer is presented");
  assert.equal(view.decision.source_card, "C131");
  assert.deepEqual(errors, []);
});
