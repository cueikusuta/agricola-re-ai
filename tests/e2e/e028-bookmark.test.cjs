"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E028 しおり (Bookmark): playing the card marks the round space three
// rounds ahead so that, at that round's start, one occupation may be played
// with its cost waived.
test("E028: playing the card schedules the free-occupation marker three rounds ahead", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E028", "E2E_SETUP_E028"],
    definitions: {E2E_SETUP_E028: richSetup("E2E_SETUP_E028")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E028"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E028");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E028") && !v.decision && !v.harvest,
    idle, 600);
  const round = view.public.round;
  view = await playMinor(ctx, "E028");
  assert.ok(owner(view).played_cards.includes("E028"));
  const saved = JSON.parse((await api("/api/save", {})).save_text);
  const deliveries = saved.game.public.players[0].round_space_deliveries?.[String(round + 3)] ?? [];
  assert.ok(deliveries.some(item => item.card_id === "E028"),
    "the marker/delivery is scheduled three rounds ahead");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E028"));
  });
  assert.deepEqual(errors, []);
});
