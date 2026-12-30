"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B095: Master Bricklayer reduces the stone cost of a major improvement by rooms beyond 2", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B095", {wood: 12, reed: 8, stone: 4, food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B095", "E2E_SETUP_B095"],
    definitions: {E2E_SETUP_B095: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B095");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B095");
  assert.ok(view.public.players[0].played_cards.includes("B095"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, safe);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  const rooms = view.public.players[0].farm.filter(cell => cell.tile === "Room" ||
    (cell.tile && typeof cell.tile === "object" && cell.tile.Room)).length;
  assert.equal(rooms, 3, "a third room was built");

  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  const before = {...view.public.players[0].supply};
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "joinery", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("joinery"));
  const after = view.public.players[0].supply;
  assert.equal(after.wood, before.wood - 2, "2 wood paid");
  assert.equal(after.stone, before.stone - 1,
    "Joinery costs 2 stone minus 1 from the third room");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B095"));
    assert.ok(loaded.public.players[0].improvements.includes("joinery"));
  });
  assert.deepEqual(errors, []);
});
