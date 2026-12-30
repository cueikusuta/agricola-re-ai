"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");

test("C136: Ranch Provost gains 4 wood on play in round 1 with 13 rounds remaining", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: ["C136"]});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C136") && !v.decision,
    idle, 300);
  const before = view.public.players[0];
  view = await playOccupation(ctx, "C136");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("C136"));
  assert.equal(after.supply.wood - before.supply.wood, 4,
    "9+ remaining rounds grants the printed 4 wood");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C136"));
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
