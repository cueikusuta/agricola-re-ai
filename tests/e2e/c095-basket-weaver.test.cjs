"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C095: Basket Weaver builds Basketmaker's Workshop for 1 stone and 1 reed on play", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C095", {food: 20, stone: 5, reed: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C095", "E2E_SETUP_C095"],
    definitions: {E2E_SETUP_C095: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C095");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C095"),
    quietPick, 400);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "C095");
  assert.ok(view.public.players[0].played_cards.includes("C095"));
  const after = view.public.players[0];
  assert.ok(after.improvements.includes("basketry"), "Basketmaker's Workshop is built");
  assert.equal(before.stone - after.supply.stone, 1, "1 stone is paid");
  assert.equal(before.reed - after.supply.reed, 1, "1 reed is paid");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C095"));
    assert.ok(loaded.public.players[0].improvements.includes("basketry"));
  });
  assert.deepEqual(errors, []);
});
