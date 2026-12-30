"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, quiet, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("C002: Stable builds one free stable and passes left", {
  timeout: 300000,
  todo: "C002 stays in the owner's played area instead of passing to the left neighbor's hand",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C002", {food: 20, wood: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C002", "E2E_SETUP_C002"],
    definitions: {E2E_SETUP_C002: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C002");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  const woodBefore = view.public.players[0].supply.wood;
  const stablesBefore = view.public.players[0].farm.filter(cell => cell.stable).length;
  view = await playMinor(ctx, "C002");
  assert.equal(view.public.players[0].supply.wood, woodBefore - 1, "C002 pays its 1 wood cost");
  assert.equal(view.public.players[0].farm.filter(cell => cell.stable).length, stablesBefore + 1,
    "C002 builds one free stable");
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  assert.ok(game.cards.hands[1].includes("C002"), "C002 passes to the left neighbor's hand");
  assert.ok(!view.public.players[0].played_cards.includes("C002"), "C002 is not kept in the owner's area");
  assert.deepEqual(errors, []);
});
