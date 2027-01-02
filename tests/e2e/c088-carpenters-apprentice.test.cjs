"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch16.cjs");

test("C088: Carpenter's Apprentice makes a wood room cost 2 less wood", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C088", {food: 20, wood: 15, reed: 6});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C088", "E2E_SETUP_C088"],
    definitions: {E2E_SETUP_C088: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C088");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C088"),
    quietPick, 400);
  view = await playOccupation(ctx, "C088");
  assert.ok(view.public.players[0].played_cards.includes("C088"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, quietPick, 400);
  const before = JSON.parse(JSON.stringify(view.public.players[0].supply));
  const cell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  const after = view.public.players[0].supply;
  assert.equal(before.wood - after.wood, 3, "C088 reduces the wood room's wood cost from 5 to 3");
  assert.equal(before.reed - after.reed, 2, "the reed cost is unchanged");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C088"));
    assert.equal(loaded.public.players[0].farm.filter(c => c.tile === "Room").length, 3);
  });
  assert.deepEqual(errors, []);
});
