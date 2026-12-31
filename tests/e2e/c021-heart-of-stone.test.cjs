"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

test("C021: Heart of Stone grows the family when the stone quarry is revealed with a free room", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C021", {food: 20, wood: 8, reed: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C021", "E2E_SETUP_C021"],
    definitions: {E2E_SETUP_C021: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C021");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("farm_expansion") &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, 600);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  assert.equal(rooms(view.public.players[0]), 3, "a third room stands empty");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") && v.public.round < 7, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "C021");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("C021"));
  assert.equal(after.supply.food, before.supply.food - 4, "C021 costs 4 food");
  assert.equal(after.family, 2, "the family has not grown yet");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 7 && !v.decision && !v.harvest && v.public.round <= 9, 1200);
  assert.equal(view.public.revealed[6], "western_quarry", "the Western Quarry is revealed in round 7");
  assert.equal(view.public.players[0].family, 3,
    "the free room allows the printed Family Growth without placing a person");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].family, 3);
    assert.ok(loaded.public.players[0].played_cards.includes("C021"));
  });
  assert.deepEqual(errors, []);
});
