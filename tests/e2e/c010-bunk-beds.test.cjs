"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

const MAJOR_COSTS = {
  fireplace2: {clay: 2},
  fireplace3: {clay: 3},
  hearth4: {clay: 4},
  hearth5: {clay: 5},
  clay_oven: {clay: 3, stone: 1},
  stone_oven: {clay: 1, stone: 3},
  well: {wood: 1, stone: 3},
  joinery: {wood: 2, stone: 2},
  pottery: {clay: 2, stone: 2},
  basketry: {reed: 2, stone: 2},
};

const affordable = (id, supply) => {
  const cost = MAJOR_COSTS[id];
  return Boolean(cost) && Object.entries(cost).every(([good, amount]) => supply[good] >= amount);
};

const rooms = player => player.farm.filter(cell => cell.tile === "Room").length;

test("C010: Bunk Beds lets a four-room house hold five family members", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C010", {wood: 40, reed: 12, clay: 24, stone: 12, food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C010", "E2E_SETUP_C010"],
    definitions: {E2E_SETUP_C010: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C010");

  for (let guard = 0; guard < 4 && rooms(view.public.players[0]) < 4; guard++) {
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
  assert.equal(rooms(view.public.players[0]), 4, "the house now has four rooms");

  for (let guard = 0; guard < 4 && view.public.players[0].improvements.length < 2; guard++) {
    view = await driveQuiet(ctx, view,
      v => v.public.active_player === 0 && !v.decision && !v.harvest &&
        v.public.workers_placed[0] < v.public.work_quota[0] &&
        v.legal.includes("major_improvement") &&
        (v.public.improvement_market ?? []).some(id => affordable(id, v.public.players[0].supply)), 900);
    const mine = new Set(view.public.players[0].improvements);
    const choice = view.public.improvement_market
      .find(id => !mine.has(id) && affordable(id, view.public.players[0].supply));
    assert.ok(choice, "an affordable major improvement is on the board");
    view = await api("/api/play", {
      space: "major_improvement",
      detail: {Buy: {improvement: choice, instant_bake: 0}},
    });
  }
  assert.equal(view.public.players[0].improvements.length, 2, "two major improvements are owned");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 900);
  view = await playMinor(ctx, "C010");
  assert.ok(view.public.players[0].played_cards.includes("C010"));

  for (let step = 0; step < 3; step++) {
    view = await driveQuiet(ctx, view,
      v => v.public.active_player === 0 && !v.decision && !v.harvest &&
        v.public.workers_placed[0] < v.public.work_quota[0] &&
        v.legal.includes("family_growth_with_room"), 1200);
    const familyBefore = view.public.players[0].family;
    view = await api("/api/play", {space: "family_growth_with_room", detail: "None"});
    assert.equal(view.public.players[0].family, familyBefore + 1,
      `family growth ${step + 1} succeeds with four rooms`);
  }
  assert.equal(view.public.players[0].family, 5,
    "Bunk Beds houses a fifth family member in the four-room house");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C010"));
    assert.equal(loaded.public.players[0].family, 5);
  });
  assert.deepEqual(errors, []);
});
