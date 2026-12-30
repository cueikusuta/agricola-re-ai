"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, leftNeighborHand, playMinor, playOccupation, start,
} = require("./support/verify-b-batch.cjs");

// Known gap: B001 prints "すぐにレンガ5と「改築」アクションを得る。改築するならば、
// 改築コストを払わなければならない". After playing B001 in the browser the
// player gains 5 clay and the card passes left, but no renovation action or
// decision is offered (`decision: null`, `renovation` absent from `available`).
// Enable once the granted renovation action is presented.
test("B001: Upscale Lifestyle grants 5 clay and a paid Renovation action, then passes left", {
  timeout: 150000,
  skip: "B001 grants 5 clay and passes left but never offers the granted Renovation action; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B001", {wood: 4});
  const ctx = await start(t, {cardIds: ["B001", "E2E_SETUP_B001"], definitions: {E2E_SETUP_B001: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B001");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  view = await playMinor(ctx, "B001");
  const after = view.public.players[0];
  assert.equal(after.supply.clay, before.supply.clay + 5, "immediate 5 clay");
  assert.equal(after.supply.wood, before.supply.wood - 3, "3 wood printed cost");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "B001").length, 1, "left neighbour receives B001");
  assert.ok(view.decision || view.available.includes("renovation"),
    "the granted Renovation action must be offered");
});
