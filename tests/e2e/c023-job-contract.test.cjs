"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C023: Job Contract uses Day Laborer and Lessons with one person", {
  timeout: 300000,
  todo: "the Web offers no control for the combined Day Laborer+Lessons action; only the plain Day Laborer action is submitted",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C023", {food: 20, wood: 4});
  const dummy = {id: "E2E_OCC_C023", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C023", "E2E_SETUP_C023", "E2E_OCC_C023"],
    definitions: {E2E_SETUP_C023: setup, E2E_OCC_C023: dummy},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C023");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("meeting_place") &&
      !v.decision && !v.harvest);
  view = await playMinor(ctx, "C023");
  assert.ok(view.public.players[0].played_cards.includes("C023"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("day_laborer") &&
      (v.public.space_occupants?.lessons ?? 0) === 0, 400);
  const before = view.public.workers_placed[0];
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  assert.equal((view.public.space_occupants?.day_laborer ?? 0) >= 1, true);
  assert.equal((view.public.space_occupants?.lessons ?? 0) >= 1, true,
    "the same person also uses the Lessons space");
  assert.equal(view.public.workers_placed[0], before + 1, "only one person is placed");
  assert.deepEqual(errors, []);
});
