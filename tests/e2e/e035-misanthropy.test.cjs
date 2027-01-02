"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, growSecondWorker, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E035 人間不信 (Misanthropy): minor improvement, cost 1 wood, 0 printed
// points. At scoring, with exactly 4/3/2 family members, gain 2/3/5 bonus.
test("E035: a family of 2 scores the 5-point Misanthropy bonus", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E035", "E2E_SETUP_E035"],
    definitions: {E2E_SETUP_E035: richOccupation("E2E_SETUP_E035")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E035"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E035");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E035"),
    idle, 600);
  const before = view.public.players[0];
  const bonusFor = {2: 5, 3: 3, 4: 2}[before.family];
  assert.ok(bonusFor >= 2, `family ${before.family} earns a Misanthropy bonus`);
  view = await playMinor(ctx, "E035");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("E035"));
  assert.equal(after.supply.wood, before.supply.wood - 1, "pays 1 wood");
  assert.equal(view.standings.scores[0].categories.card_bonus, bonusFor,
    `a ${before.family}-person family earns the ${bonusFor} bonus points`);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E035"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, bonusFor);
  });
  assert.deepEqual(errors, []);
});
