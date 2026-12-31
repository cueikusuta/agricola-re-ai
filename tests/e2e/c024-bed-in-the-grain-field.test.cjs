"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCells, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

test("C024: Bed in the Grain Field grants a family growth at the next harvest when a room is free", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C024", {food: 20, grain: 3, wood: 6, reed: 3}, [
    {OnPlayPlowField: {fields: 1, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C024", "E2E_SETUP_C024"],
    definitions: {E2E_SETUP_C024: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C024");
  const field = fieldCells(view.public.players[0])[0];
  assert.equal(typeof field, "number", "one field is plowed");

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
  assert.equal(rooms(view.public.players[0]), 3, "a third room offers space for a newborn");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"), 600);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: [{cell: field, crop: "grain", extra: false}], bake: 0}},
  });
  assert.equal(view.public.players[0].farm[field].tile.Field.crop, "grain", "a grain field stands");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") &&
      v.public.players[0].farm[field].tile.Field?.crop === "grain" &&
      v.public.round <= 4, 400);
  view = await playMinor(ctx, "C024");
  assert.ok(view.public.players[0].played_cards.includes("C024"));
  assert.equal(view.public.players[0].family, 2, "the family has not grown before the harvest");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 5 && !v.decision && !v.harvest && v.public.round <= 6, 900);
  assert.equal(view.public.players[0].family, 3,
    "the next harvest start grants the Family Growth action");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].family, 3);
    assert.ok(loaded.public.players[0].played_cards.includes("C024"));
  });
  assert.deepEqual(errors, []);
});
