"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E113 教母 (Godmother): each time the owner performs Family Growth, gain 1 vegetable.
test("E113: a completed family growth adds 1 vegetable", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E113", "E2E_SETUP_E113"],
    definitions: {E2E_SETUP_E113: richOccupation("E2E_SETUP_E113")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E113", "E113");
  view = await playOccupation(ctx, "E113");
  assert.ok(view.public.players[0].played_cards.includes("E113"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [roomCell], stables: []}}});
  view = await driveQuiet(api, view,
    v => v.legal.includes("family_growth_with_room") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const before = view.public.players[0];
  view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
  const after = view.public.players[0];
  assert.equal(after.family, before.family + 1);
  assert.equal(after.supply.vegetable, before.supply.vegetable + 1,
    "the completed family growth adds 1 vegetable");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E113"));
    assert.equal(loaded.public.players[0].supply.vegetable, before.supply.vegetable + 1);
  });
  assert.deepEqual(errors, []);
});
