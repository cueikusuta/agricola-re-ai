"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E108 ブラックベリー農家 (Blackberry Farmer): each time fences are built,
// place 1 food per fence on the remaining round spaces; collect at each round start.
test("E108: building 2 fences places 1 food on the next round space", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E108", "E2E_SETUP_E108"],
    definitions: {E2E_SETUP_E108: richOccupation("E2E_SETUP_E108")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E108", "E108");
  view = await playOccupation(ctx, "E108");
  assert.ok(view.public.players[0].played_cards.includes("E108"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const round = view.public.round;
  assert.ok(round < 4, "the fence build happens before the first harvest");
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.ok(view.public.players[0].fences.length >= 2);
  const foodAfterFence = view.public.players[0].supply.food;
  view = await driveQuiet(api, view, v => v.public.round > round);
  assert.equal(view.public.players[0].supply.food, foodAfterFence + 1,
    "1 food was placed on the next round space and collected");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E108"));
    assert.equal(loaded.public.players[0].fences.length, view.public.players[0].fences.length);
  });
  assert.deepEqual(errors, []);
});
