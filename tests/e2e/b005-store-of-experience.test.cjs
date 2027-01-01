"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  leftNeighborHand, playMinor, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B005: Store of Experience grants wood when 7 occupation cards remain in hand and passes left", {
  timeout: 150000,
}, async t => {
  const ctx = await start(t, {cardIds: ["B005"]});
  const {errors} = ctx;
  const occupationsInHand = ctx.view.hand.filter(id => id.startsWith("E2E_occupation_")).length;
  assert.equal(occupationsInHand, 7, "the hand holds 7 occupations before playing");
  const before = ctx.view.public.players[0];
  const view = await playMinor(ctx, "B005");
  const after = view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood + 1, "7 occupations in hand grants 1 wood");
  assert.equal(after.supply.stone, before.supply.stone, "no stone for the 7-card band");
  assert.equal(after.played_cards.includes("B005"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "B005").length, 1, "left neighbour receives B005");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
