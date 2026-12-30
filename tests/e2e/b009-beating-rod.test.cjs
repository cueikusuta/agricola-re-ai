"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, start} = require("./support/verify-b-batch.cjs");

// Known gap: B009 prints "すぐに葦1を得る。または葦1を牛1に交換する" — the owner
// chooses between gaining 1 reed and exchanging 1 reed for 1 cattle. With a
// reed in stock the browser offers no choice (`decision: null`) and simply
// gains 1 reed. Enable once the exchange choice is presented.
test("B009: Beating Rod offers gaining 1 reed or exchanging 1 reed for 1 cattle", {
  timeout: 150000,
  skip: "B009 auto-gains 1 reed even with reed in stock and never offers the reed-to-cattle choice; reproduction in the PR body",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B009", {reed: 2});
  const ctx = await start(t, {cardIds: ["B009", "E2E_SETUP_B009"], definitions: {E2E_SETUP_B009: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B009");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  assert.equal(before.supply.reed, 2, "the owner has a reed to exchange");
  view = await playMinor(ctx, "B009");
  assert.ok(view.decision, "B009 must present the gain-or-exchange decision");
  assert.equal(view.public.players[0].supply.reed, before.supply.reed, "no reed moves before the owner chooses");
});
