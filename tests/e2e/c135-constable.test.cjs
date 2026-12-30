"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C135: Constable grants the 9+ remaining-round tier of wood on play", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C135", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C135", "E2E_SETUP_C135"],
    definitions: {E2E_SETUP_C135: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C135");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C135"),
    quietPick, 600);
  const round = view.public.round;
  const before = view.public.players[0].supply.wood;
  view = await playOccupation(ctx, "C135");
  assert.ok(view.public.players[0].played_cards.includes("C135"));
  assert.ok(14 - round >= 9, "the card is played with 9 or more rounds left");
  assert.equal(view.public.players[0].supply.wood - before, 4, "the 9+ tier grants 4 wood");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C135"));
    assert.equal(loaded.public.players[0].supply.wood, view.public.players[0].supply.wood);
  });
  assert.deepEqual(errors, []);
});
