"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

// Known Web gap: B157's anytime animal payment is not exposed as a free
// action hint, so the Web never offers paying an animal to place food on the
// next 3/5/7 round spaces.
test("B157: Salter exposes the anytime pay-animal action to schedule food", {
  timeout: 300000,
  todo: "B157's anytime action is absent from the Web free-action hints",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B157", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B157", "E2E_SETUP_B157"],
    definitions: {E2E_SETUP_B157: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B157");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B157");
  assert.ok(view.public.players[0].played_cards.includes("B157"));
  const hints = JSON.stringify(view.free_action_hints ?? {});
  assert.match(hints, /B157/, "B157 must appear among the Web free-action hints");
  assert.deepEqual(errors, []);
});
