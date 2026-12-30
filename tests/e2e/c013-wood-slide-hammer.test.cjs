"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

test("C013: Wood Slide Hammer renovates straight to stone for 2 less stone with five wooden rooms", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C013", {wood: 28, reed: 10, food: 30, stone: 6, clay: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C013", "E2E_SETUP_C013"],
    definitions: {E2E_SETUP_C013: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C013");

  for (let guard = 0; guard < 4 && rooms(view.public.players[0]) < 5; guard++) {
    view = await driveQuiet(ctx, view,
      v => v.public.active_player === 0 && !v.decision && !v.harvest &&
        v.public.workers_placed[0] < v.public.work_quota[0] &&
        v.legal.includes("farm_expansion") &&
        (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0, 900);
    const roomCell = view.detail_hints.farm_expansion.room_cells[0];
    view = await api("/api/play", {
      space: "farm_expansion",
      detail: {Build: {rooms: [roomCell], stables: []}},
    });
  }
  assert.equal(rooms(view.public.players[0]), 5, "five wooden rooms stand on the farm");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 900);
  view = await playMinor(ctx, "C013");
  assert.ok(view.public.players[0].played_cards.includes("C013"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("house_redevelopment"), 1200);
  const before = view.public.players[0];
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  const after = view.public.players[0];
  assert.equal(after.house, "stone", "the first renovation goes straight to stone");
  assert.equal(after.supply.stone, before.supply.stone - 3,
    "five stone rooms cost 3 stone after the 2-stone discount");
  assert.equal(after.supply.reed, before.supply.reed - 1, "the renovation still pays 1 reed");
  assert.equal(after.supply.clay, before.supply.clay, "no clay renovation is paid");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].house, "stone");
    assert.equal(loaded.public.players[0].supply.stone, after.supply.stone);
  });
  assert.deepEqual(errors, []);
});
