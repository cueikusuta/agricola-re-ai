"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");

test("C137: Charcoal Burner gains 1 wood and 1 food when a baking improvement is played", {
  timeout: 240000,
}, async t => {
  const ctx = await start(t, {players: 3, cardIds: ["C137", "D064"]});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("C137") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "C137");
  assert.ok(view.public.players[0].played_cards.includes("C137"));
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D064") && !v.decision,
    idle, 300);
  const before = view.public.players[0];
  const played = await playMinor(ctx, "D064");
  const after = played.public.players[0];
  assert.ok(after.played_cards.includes("D064"));
  assert.equal(after.supply.wood - before.supply.wood, 1, "a baking improvement grants 1 wood");
  assert.equal(after.supply.food - before.supply.food, 1, "a baking improvement grants 1 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D064"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
