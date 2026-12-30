"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C127: Lover pays the remaining rounds in food and grows the family without a room on play", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C127", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C127", "E2E_SETUP_C127"],
    definitions: {E2E_SETUP_C127: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C127");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C127"),
    quietPick, 600);
  const round = view.public.round;
  const before = view.public.players[0];
  view = await playOccupation(ctx, "C127");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("C127"));
  assert.equal(after.family, before.family + 1, "the family grows without a room");
  assert.equal(before.supply.food - after.supply.food, (14 - round) + 1,
    "food equal to the remaining rounds is paid, plus the 1-food Lessons fee");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C127"));
    assert.equal(loaded.public.players[0].family, after.family);
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
