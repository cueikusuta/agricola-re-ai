"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCells, fields, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C014: Straw-Thatched Roof waives reed for renovation and room building", {
  timeout: 480000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C014", {food: 20, grain: 6, wood: 10, clay: 6}, [
    {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C014", "E2E_SETUP_C014"],
    definitions: {E2E_SETUP_C014: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C014");
  const cells = fieldCells(view.public.players[0]);
  assert.equal(cells.length, 3, "three empty fields are plowed");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"), 600);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: cells.map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });
  assert.equal(fields(view.public.players[0]).filter(cell => cell.tile.Field.crop === "grain").length, 3,
    "three grain fields are standing");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") &&
      fields(v.public.players[0]).filter(cell => cell.tile.Field.crop === "grain").length >= 3, 400);
  view = await playMinor(ctx, "C014");
  assert.ok(view.public.players[0].played_cards.includes("C014"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "the printed victory point applies");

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
  assert.equal(after.house, "clay", "the house is renovated to clay");
  assert.equal(after.supply.clay, before.supply.clay - 2, "two rooms pay 2 clay");
  assert.equal(after.supply.reed, before.supply.reed,
    "the renovation needs no reed while the Straw-Thatched Roof is in play");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C014"));
    assert.equal(loaded.public.players[0].house, "clay");
    assert.equal(loaded.public.players[0].supply.reed, after.supply.reed);
  });
  assert.deepEqual(errors, []);
});
