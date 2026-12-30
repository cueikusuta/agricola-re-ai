"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {readGame} = require("./support/verify-batch10.cjs");

test("B066: Sack Cart reserves 1 grain on rounds 5, 8, 11 and 14 and collects it at each round start", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B066", {wood: 3, food: 20});
  const second = setupOccupation("E2E_OCC_B066", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B066", "E2E_SETUP_B066", "E2E_OCC_B066"],
    definitions: {E2E_SETUP_B066: setup, E2E_OCC_B066: second},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B066");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B066", "lessons");
  assert.equal(view.public.players[0].played_cards.length, 2, "two occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const playRound = view.public.round;
  const before = view.public.players[0];
  view = await playMinor(ctx, "B066");
  assert.ok(view.public.players[0].played_cards.includes("B066"));
  assert.equal(view.public.players[0].supply.wood, before.supply.wood - 2, "2 wood cost");

  const game = await readGame(ctx);
  const deliveries = game.public.players[0].round_space_deliveries ?? {};
  const expected = [5, 8, 11, 14].filter(round => round > playRound).map(String);
  assert.deepEqual(Object.keys(deliveries).sort((a, b) => Number(a) - Number(b)), expected,
    "grain is placed on each remaining round 5/8/11/14 space");
  for (const round of expected) {
    const entry = deliveries[round].find(item => item.card_id === "B066");
    assert.ok(entry, `round ${round} holds the B066 grain`);
    assert.deepEqual(entry.payload, {good: {good: "grain", amount: 1}});
  }

  const grainBefore = view.public.players[0].supply.grain;
  view = await driveUntil(api, view, v => v.public.round >= 5 && !v.decision, safe, 400);
  assert.equal(view.public.players[0].supply.grain, grainBefore + 1,
    "the round 5 start collects the grain placed on its space");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B066"));
  });
  assert.deepEqual(errors, []);
});
