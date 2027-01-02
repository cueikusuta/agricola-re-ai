"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const secondOccupation = {
  id: "E2E_SECOND_C116", kind: "occupation", cost: [], points: 0, effects: [],
};

test("C116: Furniture Maker gains 1 wood on play and 1 wood per food paid for a later occupation", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C116",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C116", "E2E_SETUP_C116", "E2E_SECOND_C116"],
    definitions: {E2E_SETUP_C116: setup, E2E_SECOND_C116: secondOccupation},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C116");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C116"),
    quietPick, 400);
  const woodBeforePlay = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "C116");
  assert.ok(view.public.players[0].played_cards.includes("C116"));
  assert.equal(view.public.players[0].supply.wood - woodBeforePlay, 1,
    "C116 gains 1 wood on play");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("E2E_SECOND_C116"),
    quietPick, 400);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "E2E_SECOND_C116");
  assert.ok(view.public.players[0].played_cards.includes("E2E_SECOND_C116"));
  assert.equal(view.public.players[0].supply.wood - before.wood, 1,
    "C116 grants 1 wood for the 1 food occupation fee paid");
  assert.equal(before.food - view.public.players[0].supply.food, 1, "the 1 food fee was paid");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C116"));
    assert.ok(loaded.public.players[0].played_cards.includes("E2E_SECOND_C116"));
  });
  assert.deepEqual(errors, []);
});
