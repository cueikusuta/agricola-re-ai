"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// D163 旅する壁職人 (Traveling Mason): playing the occupation grants 2 stone.
test("D163: playing the occupation grants the printed 2 stone", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["D163", "E2E_SETUP_D163"],
    definitions: {E2E_SETUP_D163: richSetup("E2E_SETUP_D163")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D163"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D163");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D163") && !v.decision && !v.harvest,
    idle, 600);
  const before = owner(view).supply.stone;
  view = await playOccupation(ctx, "D163");
  assert.ok(owner(view).played_cards.includes("D163"));
  assert.equal(owner(view).supply.stone, before + 2,
    "on-play grants exactly 2 stone");
  const after = owner(view).supply.stone;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D163"));
    assert.equal(loaded.public.players[0].supply.stone, after);
  });
  assert.deepEqual(errors, []);
});
