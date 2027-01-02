"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

function woodFirst(view) {
  const space = ["forest", "copse", "grove"].find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
}

// E093 牽引役 (Motivator): on the first turn of a round with no unused
// farmyard space, may place one person from the supply for that round.
test("E093: a fully used farmyard grants a temporary third worker next round", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E093", "E2E_SETUP_E093"],
    definitions: {E2E_SETUP_E093: richOccupation("E2E_SETUP_E093")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E093", "E093");
  view = await playOccupation(ctx, "E093");
  assert.ok(view.public.players[0].played_cards.includes("E093"));
  const choose = v => {
    if (v.public.players[0].supply.wood < 14) {
      const wood = woodFirst(v);
      if (wood) return wood;
    }
    const space = ["clay_pit", "reed_bank", "fishing", "day_laborer"].find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  view = await driveQuiet(api, view, v => v.public.players[0].supply.wood >= 14, choose);
  view = await driveQuiet(api, view,
    v => v.legal.includes("fencing") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0], choose);
  view = await api("/api/play", {
    space: "fencing",
    detail: {Fence: {pastures: [[1, 2, 3, 4, 6, 7, 8, 9, 11, 12, 13, 14]]}},
  });
  assert.equal(view.public.players[0].fences.length, 14);
  view = await driveQuiet(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0], choose);
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [], stables: [10]}}});
  assert.equal(view.public.players[0].farm[10].stable, true);
  const round = view.public.round;
  view = await driveQuiet(api, view, v => v.public.round > round, choose);
  assert.equal(view.public.round, round + 1);
  assert.equal(view.public.work_quota[0], 3,
    "E093 adds one temporary worker for the round after the farmyard is full");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E093"));
    assert.equal(loaded.public.work_quota[0], 3);
  });
  assert.deepEqual(errors, []);
});
