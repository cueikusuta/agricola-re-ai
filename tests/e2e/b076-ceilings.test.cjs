"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {chooseAvoiding, readGame} = require("./support/verify-batch10.cjs");

test("B076: Ceilings places 1 wood on the next five round spaces and removes them on renovation", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B076", {clay: 4, reed: 6, stone: 6, food: 24});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B076", "E2E_SETUP_B076"],
    definitions: {E2E_SETUP_B076: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B076");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const playRound = view.public.round;
  const before = view.public.players[0];
  view = await playMinor(ctx, "B076");
  assert.ok(view.public.players[0].played_cards.includes("B076"));
  assert.equal(view.public.players[0].supply.clay, before.supply.clay - 1, "1 clay cost");

  let game = await readGame(ctx);
  let deliveries = game.public.players[0].round_space_deliveries ?? {};
  const expected = [];
  for (let offset = 1; offset <= 5; offset++) {
    if (playRound + offset <= 14) expected.push(playRound + offset);
  }
  const keys = Object.keys(deliveries).filter(
    key => (deliveries[key] ?? []).some(entry => entry.card_id === "B076"));
  assert.deepEqual(keys.sort((a, b) => Number(a) - Number(b)), expected.map(String),
    "wood is placed on each of the next five round spaces");
  for (const key of keys) {
    const entry = deliveries[key].find(item => item.card_id === "B076");
    assert.deepEqual(entry.payload, {good: {good: "wood", amount: 1}});
  }

  const woodBefore = view.public.players[0].supply.wood;
  view = await driveUntil(api, view, v => v.public.round >= playRound + 1 && !v.decision,
    chooseAvoiding(["forest", "copse", "grove"]), 400);
  assert.equal(view.public.players[0].supply.wood, woodBefore + 1,
    "the next round start collects the first placed wood");

  // Renovate next; the wood still scheduled on later rounds is removed.
  view = await driveUntil(api, view,
    v => v.legal.includes("house_redevelopment") && !v.decision && !v.harvest &&
      v.public.workers_placed[0] === 0,
    safe, 400);
  game = await readGame(ctx);
  deliveries = game.public.players[0].round_space_deliveries ?? {};
  const remaining = Object.keys(deliveries).filter(
    key => (deliveries[key] ?? []).some(entry => entry.card_id === "B076"));
  assert.ok(remaining.length > 0, "some B076 wood is still scheduled before the renovation");
  view = await api("/api/play", {space: "house_redevelopment", detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}}});
  assert.equal(view.public.players[0].house, "clay", "the house is renovated to clay");
  game = await readGame(ctx);
  deliveries = game.public.players[0].round_space_deliveries ?? {};
  const cancelled = Object.keys(deliveries).filter(
    key => (deliveries[key] ?? []).some(entry => entry.card_id === "B076"));
  assert.deepEqual(cancelled, [], "the scheduled B076 wood is removed on renovation");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B076"));
    assert.equal(loaded.public.players[0].house, "clay");
  });
  assert.deepEqual(errors, []);
});
