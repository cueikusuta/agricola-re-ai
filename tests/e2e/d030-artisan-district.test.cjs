"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {plainOccupation, richSetup} = require("./support/verify-batch19.cjs");

test("D030: Artisan District scores 2 bonus points with three bottom-row major improvements", {
  timeout: 360000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D030");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D030", "E2E_SETUP_D030", "S1", "S2"],
    definitions: {E2E_SETUP_D030: setup, S1: plainOccupation("S1"), S2: plainOccupation("S2")},
  });
  const {api, errors} = ctx;
  let view = ctx.view;
  for (const id of ["E2E_SETUP_D030", "S1", "S2"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && v.hand.includes(id) && !v.decision,
      idle, 400);
    view = await playOccupation(ctx, id, "lessons");
  }
  for (const improvement of ["joinery", "pottery", "basketry"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && !v.decision,
      idle, 400);
    view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement, instant_bake: 0}}});
  }
  assert.deepEqual(view.public.players[0].improvements, ["joinery", "pottery", "basketry"]);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D030") && !v.decision,
    idle, 400);
  const played = await playMinor(ctx, "D030");
  assert.equal(played.standings.scores[0].categories.card_bonus, 2,
    "3 bottom-row major improvements score 2 bonus points");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 2);
  });
  assert.deepEqual(errors, []);
});
