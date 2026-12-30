"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {playMinor, start} = require("./support/verify-b-batch.cjs");

// B003 prints a choice — randomly reveal one occupation from hand, then either
// pay 2 food to play it or give it to the left neighbour. The browser now
// presents the pay-or-pass decision before any food or occupation moves.
test("B003: Moonshine offers paying 2 food to play the random occupation or passing it left", {
  timeout: 150000,
}, async t => {
  const ctx = await start(t, {cardIds: ["B003"]});
  const before = ctx.view.public.players[0].supply.food;
  const view = await playMinor(ctx, "B003");
  const played = view.public.players[0].played_cards;
  assert.ok(view.decision, "B003 must present the pay-2-food-or-pass decision");
  assert.equal(view.public.players[0].supply.food, before, "no food moves before the owner chooses");
  assert.equal(played.length, 0, "no occupation is played before the owner chooses");
});
