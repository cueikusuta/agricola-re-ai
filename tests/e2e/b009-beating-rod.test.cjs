"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, idleAction, leftNeighborHand, playMinor, playOccupation, readSavedGame, start,
} = require("./support/verify-b-batch.cjs");

// B009 prints "すぐに葦1を得る。または葦1を牛1に交換する" — the owner chooses
// between gaining 1 reed and exchanging 1 reed for 1 cattle. With a reed in
// stock the browser must present the gain-or-exchange decision first.
test("B009: Beating Rod offers gaining 1 reed or exchanging 1 reed for 1 cattle", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B009", {reed: 2});
  const ctx = await start(t, {cardIds: ["B009", "E2E_SETUP_B009"], definitions: {E2E_SETUP_B009: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B009");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  assert.equal(before.supply.reed, 2, "the owner has a reed to exchange");
  view = await playMinor(ctx, "B009");
  assert.equal(view.decision?.type, "b009_choice", "B009 must present the gain-or-exchange decision");
  assert.equal(view.public.players[0].supply.reed, before.supply.reed, "no reed moves before the owner chooses");
  const resolved = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    choice: "exchange",
  });
  assert.equal(resolved.decision ?? null, null, "the gain-or-exchange choice resolves");
  assert.equal(resolved.public.players[0].supply.reed, before.supply.reed - 1,
    "the exchange pays 1 reed");
  const saved = await readSavedGame(ctx);
  assert.equal(saved.public.players[0].supply.reed, before.supply.reed - 1);
  assert.equal(saved.public.players[0].played_cards.includes("B009"), false,
    "the traveling minor passes left after its choice");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "B009").length, 1,
    "the left neighbour receives B009");
});
