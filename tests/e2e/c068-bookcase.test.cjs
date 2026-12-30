"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C068: Bookcase grants 1 vegetable after each later occupation played by the owner", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C068", {food: 20, wood: 10});
  const filler = setupOccupation("E2E_FILL_C068", {food: 1});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C068", "E2E_SETUP_C068", "E2E_FILL_C068"],
    definitions: {E2E_SETUP_C068: setup, E2E_FILL_C068: filler},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C068");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C068");
  assert.ok(view.public.players[0].played_cards.includes("C068"));
  const vegetableAfterPlay = view.public.players[0].supply.vegetable;

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("E2E_FILL_C068"),
    quietPick, 400);
  view = await playOccupation(ctx, "E2E_FILL_C068");
  assert.equal(view.public.players[0].supply.vegetable, vegetableAfterPlay + 1,
    "C068 adds 1 vegetable after the next occupation is played");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C068"));
    assert.ok(loaded.public.players[0].played_cards.includes("E2E_FILL_C068"));
  });
  assert.deepEqual(errors, []);
});
