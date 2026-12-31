"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {BASE} = require("./support/verify-batch2.cjs");
const {chooseAvoiding, readGame} = require("./support/verify-batch10.cjs");

test("B074: Thick Forest needs 5 clay, places 1 wood on each remaining even round and collects it", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B074", {clay: 6, food: 16});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B074", "E2E_SETUP_B074"],
    definitions: {E2E_SETUP_B074: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B074");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const playRound = view.public.round;
  view = await playMinor(ctx, "B074");
  assert.ok(view.public.players[0].played_cards.includes("B074"));

  const game = await readGame(ctx);
  const deliveries = game.public.players[0].round_space_deliveries ?? {};
  const expected = [];
  for (let round = playRound + 1; round <= 14; round++) {
    if (round % 2 === 0) expected.push(round);
  }
  const keys = Object.keys(deliveries).filter(
    key => (deliveries[key] ?? []).some(entry => entry.card_id === "B074"));
  assert.deepEqual(keys.sort((a, b) => Number(a) - Number(b)), expected.map(String),
    "wood is placed on every still-unstarted even round");
  for (const key of keys) {
    const entry = deliveries[key].find(item => item.card_id === "B074");
    assert.deepEqual(entry.payload, {good: {good: "wood", amount: 1}});
  }

  const nextEven = expected[0];
  const woodBefore = view.public.players[0].supply.wood;
  view = await driveUntil(api, view, v => v.public.round >= nextEven && !v.decision,
    chooseAvoiding(["forest", "copse", "grove"]), 400);
  assert.equal(view.public.players[0].supply.wood, woodBefore + 1,
    `the round ${nextEven} start collects the placed wood`);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B074"));
    assert.equal(loaded.public.players[0].supply.wood, view.public.players[0].supply.wood);
  });

  // The prerequisite rejects a player who holds fewer than 5 clay.
  const lowSetup = setupOccupation("E2E_SETUP_B074_LOW", {clay: 1, food: 10});
  const lowCtx = await start(t, {
    players: 2,
    cardIds: ["B074", "E2E_SETUP_B074_LOW"],
    definitions: {E2E_SETUP_B074_LOW: lowSetup},
  });
  const lowView = await playOccupation(lowCtx, "E2E_SETUP_B074_LOW");
  const low = await driveUntil(lowCtx.api, lowView,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const rejected = await lowCtx.page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "B074"}}},
  });
  assert.equal(rejected.ok(), false, "fewer than 5 clay must reject B074");
  assert.deepEqual(errors, []);
});
