"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, leftNeighborHand, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B002: Mini Pasture builds a free one-cell pasture and passes to the left neighbour", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B002", {food: 3});
  const ctx = await start(t, {cardIds: ["B002", "E2E_SETUP_B002"], definitions: {E2E_SETUP_B002: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B002");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  assert.equal(before.pastures.length, 0);
  assert.equal(before.supply.wood, 0, "no wood before the free pasture");
  await ctx.reload();
  view = await playMinor(ctx, "B002");
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 2, "2 food printed cost");
  assert.equal(after.supply.wood, 0, "the pasture fence costs no wood");
  assert.equal(after.pastures.length, 1, "one pasture is created");
  assert.deepEqual(after.pastures[0].cells, [1], "the pasture is one cell");
  assert.equal(after.played_cards.includes("B002"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "B002").length, 1, "left neighbour receives B002");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pastures.length, 1);
    assert.equal(loaded.public.players[0].supply.wood, 0);
  });
  assert.deepEqual(errors, []);
});
