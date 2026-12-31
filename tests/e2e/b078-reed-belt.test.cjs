"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {chooseAvoiding, readGame} = require("./support/verify-batch10.cjs");

test("B078: Reed Belt places 1 reed on rounds 5, 8, 10 and 12 and collects it at each round start", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B078", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B078", "E2E_SETUP_B078"],
    definitions: {E2E_SETUP_B078: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B078");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const playRound = view.public.round;
  const before = view.public.players[0];
  view = await playMinor(ctx, "B078");
  assert.ok(view.public.players[0].played_cards.includes("B078"));
  assert.equal(view.public.players[0].supply.food, before.supply.food - 2, "2 food cost");

  const game = await readGame(ctx);
  const deliveries = game.public.players[0].round_space_deliveries ?? {};
  const expected = [5, 8, 10, 12].filter(round => round > playRound).map(String);
  const keys = Object.keys(deliveries).filter(
    key => (deliveries[key] ?? []).some(entry => entry.card_id === "B078"));
  assert.deepEqual(keys.sort((a, b) => Number(a) - Number(b)), expected,
    "reed is placed on round spaces 5, 8, 10 and 12");
  for (const key of expected) {
    const entry = deliveries[key].find(item => item.card_id === "B078");
    assert.deepEqual(entry.payload, {good: {good: "reed", amount: 1}});
  }

  const reedBefore = view.public.players[0].supply.reed;
  view = await driveUntil(api, view, v => v.public.round >= 5 && !v.decision,
    chooseAvoiding(["reed_bank"]), 400);
  assert.equal(view.public.players[0].supply.reed, reedBefore + 1,
    "the round 5 start collects the reed placed on its space");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B078"));
    assert.equal(loaded.public.players[0].supply.reed, view.public.players[0].supply.reed);
  });
  assert.deepEqual(errors, []);
});
