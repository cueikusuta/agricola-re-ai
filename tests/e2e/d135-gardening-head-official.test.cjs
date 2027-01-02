"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D135 園芸事務長 (Gardening Head Official): on play, the highest 3/6/9
// complete-unstarted-round tier grants 2/3/4 wood; at scoring, the player(s)
// with the most vegetables standing on fields gain 2 bonus points.
test("D135: playing in round 2 with 12 unstarted rounds grants 4 wood", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D135");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D135", "E2E_SETUP_D135"],
    definitions: {E2E_SETUP_D135: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D135"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D135");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D135") && v.public.round >= 2 && !v.decision && !v.harvest,
    idle, 600);
  const round = view.public.round;
  const before = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "D135");
  assert.ok(view.public.players[0].played_cards.includes("D135"));
  const unstarted = 14 - round;
  const expected = unstarted >= 9 ? 4 : unstarted >= 6 ? 3 : unstarted >= 3 ? 2 : 0;
  assert.equal(view.public.players[0].supply.wood, before + expected,
    `the on-play wood matches the ${unstarted}-unstarted-rounds tier`);
  const after = view.public.players[0].supply.wood;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D135"));
    assert.equal(loaded.public.players[0].supply.wood, after);
  });
  assert.deepEqual(errors, []);
});
