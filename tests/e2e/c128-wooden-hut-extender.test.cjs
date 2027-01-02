"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quietPick, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

test("C128: Wooden Hut Extender charges 5/4/3 wood for a wooden room by round", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C128", {food: 30, wood: 20, reed: 5, clay: 5, stone: 5});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C128", "E2E_SETUP_C128"],
    definitions: {E2E_SETUP_C128: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C128");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C128"),
    quietPick, 600);
  view = await playOccupation(ctx, "C128");
  assert.ok(view.public.players[0].played_cards.includes("C128"));

  const tiers = [[3, 5], [6, 4], [8, 3]];
  for (const [minRound, expected] of tiers) {
    view = await driveUntil(api, view,
      v => v.public.round >= minRound && v.legal.includes("farm_expansion") &&
        v.public.active_player === 0 && !v.decision && !v.harvest &&
        (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0,
      quietPick, 800);
    const before = view.public.players[0].supply;
    const cell = view.detail_hints.farm_expansion.room_cells[0];
    view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
    const after = view.public.players[0].supply;
    assert.equal(before.wood - after.wood, expected,
      `a wooden room at round ${view.public.round} costs ${expected} wood`);
    assert.equal(before.reed - after.reed, 1, "a wooden room still costs 1 reed");
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C128"));
  });
  assert.deepEqual(errors, []);
});
