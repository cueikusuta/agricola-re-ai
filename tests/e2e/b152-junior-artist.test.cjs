"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

// Known Web gap: Day Laborer resolves with decision null; the optional move of
// the same worker to the empty Small Theater / Lessons space is never offered.
test("B152: Junior Artist offers moving the Day Laborer worker to Small Theater or Lessons for 1 food", {
  timeout: 360000,
  todo: "B152 resolves with decision null after Day Laborer and offers no move choice",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B152", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B152", "E2E_SETUP_B152"],
    definitions: {E2E_SETUP_B152: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B152");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B152");
  assert.ok(view.public.players[0].played_cards.includes("B152"));
  view = await driveUntil(api, view,
    v => v.legal.includes("day_laborer") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 400);
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.ok(view.decision, "B152 must offer the optional move to Small Theater or Lessons");
  assert.equal(view.decision.source_card, "B152");
  assert.deepEqual(errors, []);
});
