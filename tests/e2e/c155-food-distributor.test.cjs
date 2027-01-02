"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C155: Food Distributor gains 1 grain on play and 1 food per occupied round-space card at returning home", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C155", {food: 30, wood: 10, reed: 2});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C155", "E2E_SETUP_C155"],
    definitions: {E2E_SETUP_C155: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C155");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C155"),
    quietPick, 600);
  const round = view.public.round;
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "C155");
  assert.ok(view.public.players[0].played_cards.includes("C155"));
  assert.equal(view.public.players[0].supply.grain - before.grain, 1, "1 grain on play");

  const roundSpace = view.public.revealed[view.public.revealed.length - 1];
  assert.ok(view.legal.includes(roundSpace), `the round-${round} card space ${roundSpace} is offered`);
  const foodBeforeReturn = view.public.players[0].supply.food;
  view = await api("/api/play", {space: roundSpace, detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(view.public.round, round + 1, "the round advances to returning home");
  assert.equal(view.public.players[0].supply.food - foodBeforeReturn, 1,
    "the occupied round-space card grants 1 food at returning home");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C155"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
