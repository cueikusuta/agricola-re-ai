"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, setupOccupation, start, quietPick, nextRound,
} = require("./support/verify-batch16.cjs");

test("C075: Firewood places 1 wood on itself at returning home", {
  timeout: 300000,
  todo: "C075's returning-home wood is not stored in the observable Web state (no card accumulation appears and the card counter stays at 1)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C075", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C075", "E2E_SETUP_C075"],
    definitions: {E2E_SETUP_C075: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C075");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C075");
  assert.ok(view.public.players[0].played_cards.includes("C075"));
  view = await nextRound(api, view, quietPick);
  const stored = view.public.card_accumulations?.["0"]?.["C075"]?.wood ?? 0;
  assert.equal(stored, 1, "C075 places 1 wood on itself at returning home");
  assert.deepEqual(errors, []);
});
