"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, growSecondWorker, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E029 家宝 (Heirloom): free minor improvement, prerequisite: a person on the
// Day Laborer space; 2 printed points and no further effect.
test("E029: Heirloom is played while a person stands on Day Laborer and scores 2", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_E029");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E029", "E2E_SETUP_E029"],
    definitions: {E2E_SETUP_E029: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E029"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E029");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.public.round >= 3 && v.legal.includes("day_laborer") &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  view = await api("/api/play", {space: "day_laborer", detail: "None"});
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E029"),
    idle, 600);
  view = await playMinor(ctx, "E029");
  assert.ok(view.public.players[0].played_cards.includes("E029"));
  assert.equal(view.standings.scores[0].categories.cards, 2, "two printed points");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E029"));
    assert.equal(loaded.standings.scores[0].categories.cards, 2);
  });
  assert.deepEqual(errors, []);
});
