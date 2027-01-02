"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "reed_bank"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("B126: Carpenter reduces a new room to 3 matching material and 2 reed", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B126", {food: 20, wood: 12, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B126", "E2E_SETUP_B126"],
    definitions: {E2E_SETUP_B126: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B126");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick);
  view = await playOccupation(ctx, "B126");
  assert.ok(view.public.players[0].played_cards.includes("B126"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, quietPick, 400);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  const before = view.public.players[0].supply;
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 3, "the wooden room costs 3 wood, not 5");
  assert.equal(after.reed, before.reed - 2, "the room still costs 2 reed");
  assert.equal(view.public.players[0].farm.filter(cell => cell.tile === "Room").length, 3);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B126"));
  });
  assert.deepEqual(errors, []);
});
