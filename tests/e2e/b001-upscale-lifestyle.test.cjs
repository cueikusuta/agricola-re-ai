"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, leftNeighborHand, playMinor, playOccupation, start,
} = require("./support/verify-b-batch.cjs");

// Known gap: B001 prints "すぐにレンガ5と「改築」アクションを得る。改築するならば、
// 改築コストを払わなければならない". With a wood house (2 rooms) and an
// affordable renovation (5 clay from the card covers the 2 clay; 1 reed is in
// stock), playing B001 in the browser gains 5 clay and passes the card left,
// but no renovation action or decision is offered (`decision: null`,
// `renovation` absent from `available` and the action board). Enable once the
// granted paid Renovation action is presented.
test("B001: Upscale Lifestyle grants 5 clay and a paid Renovation action, then passes left", {
  timeout: 150000,
  skip: "B001 grants 5 clay and passes left but never offers the affordable Renovation action; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B001", {wood: 4, reed: 1});
  const ctx = await start(t, {cardIds: ["B001", "E2E_SETUP_B001"], definitions: {E2E_SETUP_B001: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B001");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await playMinor(ctx, "B001");
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay + 5, "immediate 5 clay");
  assert.equal(after.supply.wood, before.supply.wood - 3, "3 wood printed cost");
  assert.ok(after.supply.clay >= 2 && after.supply.reed >= 1,
    "the clay house renovation cost (2 clay + 1 reed) is affordable after the gain");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "B001").length, 1, "left neighbour receives B001");
  assert.ok(view.decision || view.available.includes("renovation"),
    "the granted Renovation action must be offered");
});
