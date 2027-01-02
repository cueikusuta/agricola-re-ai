"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, growSecondWorker, idle, playMinor, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E046 睡蓮の池 (Waterlily Pond): minor improvement, free, prerequisite exactly
// 2 occupations, 1 printed point. Place 1 food on each of the next 2 round
// spaces; gain it at each round start.
test("E046: with exactly 2 occupations the next 2 round spaces each carry 1 food", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E046", "E2E_SETUP_E046_A", "E2E_SETUP_E046_B"],
    definitions: {
      E2E_SETUP_E046_A: richOccupation("E2E_SETUP_E046_A"),
      E2E_SETUP_E046_B: richOccupation("E2E_SETUP_E046_B"),
    },
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E046_A"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E046_A");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E2E_SETUP_E046_B"),
    idle, 600);
  view = await playOccupation(ctx, "E2E_SETUP_E046_B");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E046"),
    idle, 600);
  const playRound = view.public.round;
  view = await playMinor(ctx, "E046");
  assert.ok(view.public.players[0].played_cards.includes("E046"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  const save = await readSave(ctx);
  const deliveries = save.game.public.players[0].round_space_deliveries;
  const expectedRounds = [playRound + 1, playRound + 2];
  assert.deepEqual(Object.keys(deliveries).map(Number), expectedRounds,
    "food is scheduled on the next 2 round spaces");
  for (const round of expectedRounds) {
    assert.deepEqual(deliveries[round][0].payload, {good: {good: "food", amount: 1}},
      `round ${round} carries 1 food`);
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E046"));
  });
  assert.deepEqual(errors, []);
});
