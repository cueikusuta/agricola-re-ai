"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  leftNeighborHand, playMinor, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B004: Wood Pile gains one wood per own worker on accumulation spaces and passes left", {
  timeout: 150000,
}, async t => {
  const ctx = await start(t, {cardIds: ["B004"]});
  const {page, errors} = ctx;
  await ctx.reload();
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  let view = cut.view;
  assert.equal(view.public.workers_placed[0], 1, "one own worker stands on the forest accumulation space");
  const before = view.public.players[0];
  assert.equal(before.supply.wood, 3, "the forest pile gave 3 wood");
  view = await playMinor(ctx, "B004");
  const after = view.public.players[0];
  assert.equal(after.supply.wood, before.supply.wood + 1, "gains 1 wood for the one worker on an accumulation space");
  assert.equal(after.played_cards.includes("B004"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "B004").length, 1, "left neighbour receives B004");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
