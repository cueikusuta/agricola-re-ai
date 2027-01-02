"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E032 身廊 (Nave): at scoring, gain 1 bonus point for each of the five
// vertical farmyard columns that contains at least one room.
test("E032: the starting rooms' single column grants 1 card bonus point", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E032", "E2E_SETUP_E032"],
    definitions: {E2E_SETUP_E032: richSetup("E2E_SETUP_E032", {stone: 20, reed: 20})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E032"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E032");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E032") && !v.decision && !v.harvest,
    idle, 600);
  const before = view.standings.scores[0].categories.card_bonus;
  view = await playMinor(ctx, "E032");
  assert.ok(owner(view).played_cards.includes("E032"));
  const rooms = owner(view).farm.map((cell, index) => cell.tile === "Room" ? index : -1).filter(i => i >= 0);
  const columns = new Set(rooms.map(index => index % 5)).size;
  assert.equal(view.standings.scores[0].categories.card_bonus, before + columns,
    "one card bonus point per column that contains a room");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E032"));
  });
  assert.deepEqual(errors, []);
});
