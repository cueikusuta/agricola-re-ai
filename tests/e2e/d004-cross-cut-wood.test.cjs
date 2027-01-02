"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");
const {plainOccupation} = require("./support/verify-batch19.cjs");

test("D004: Cross-Cut Wood grants wood equal to stored stone and passes left", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_D004", {food: 10, stone: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D004", "E2E_SETUP_D004", "S1", "S2"],
    definitions: {E2E_SETUP_D004: setup, S1: plainOccupation("S1"), S2: plainOccupation("S2")},
  });
  const {api, errors} = ctx;
  let view = ctx.view;
  for (const id of ["E2E_SETUP_D004", "S1", "S2"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("lessons") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && v.hand.includes(id) && !v.decision,
      idle, 400);
    view = await playOccupation(ctx, id, "lessons");
  }
  assert.equal(view.public.players[0].played_cards.length, 3, "three occupations are in play");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D004") && !v.decision,
    idle, 400);
  const before = view.public.players[0];
  const played = await playMinor(ctx, "D004");
  const after = played.public.players[0];
  assert.equal(after.supply.wood - before.supply.wood, before.supply.stone,
    "1 wood per stone in the owner's stock");
  assert.equal(after.supply.food - before.supply.food, -1, "food 1 is paid");
  assert.equal(after.played_cards.includes("D004"), false, "the card is not kept in front of the owner");
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  assert.ok(game.cards.hands[1].includes("D004"), "the card passes to the left neighbour's hand");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
  });
  assert.deepEqual(errors, []);
});
