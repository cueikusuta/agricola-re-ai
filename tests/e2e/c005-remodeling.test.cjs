"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, neighborHand, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C005: Remodeling gains 1 clay per clay room and per major improvement, then passes left", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C005", {food: 20, clay: 8, reed: 4, wood: 8, stone: 2});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C005", "E2E_SETUP_C005"],
    definitions: {E2E_SETUP_C005: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C005");
  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("house_redevelopment"), 600);
  view = await api("/api/play", {
    space: "house_redevelopment",
    detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
  });
  assert.equal(view.public.players[0].house, "clay", "the house is renovated to clay");
  const clayRooms = view.public.players[0].farm.filter(cell => cell.tile === "Room").length;
  assert.equal(clayRooms, 2, "both rooms are clay rooms");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 600);
  const before = view.public.players[0];
  assert.equal(before.improvements.length, 0, "no major improvement is owned yet");
  view = await playMinor(ctx, "C005");
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "C005 costs 1 food");
  assert.equal(after.supply.clay, before.supply.clay + 2,
    "two clay rooms grant 2 clay");
  assert.equal(after.played_cards.includes("C005"), false, "C005 leaves the owner's area");
  assert.ok((await neighborHand(ctx)).includes("C005"), "C005 passes to the left neighbor");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.clay, after.supply.clay);
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
