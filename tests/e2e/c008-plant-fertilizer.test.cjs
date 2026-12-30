"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCells, fields, neighborHand, playMinor, playOccupation, saveReload,
  setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C008: Plant Fertilizer adds one matching good to every single-good field and passes left", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C008", {food: 20, grain: 2}, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C008", "E2E_SETUP_C008"],
    definitions: {E2E_SETUP_C008: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C008");
  const cells = fieldCells(view.public.players[0]);
  assert.equal(cells.length, 2, "two empty fields are plowed");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"), 600);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: cells.map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });
  assert.ok(fields(view.public.players[0]).every(cell => cell.tile.Field.crop === "grain"),
    "both fields hold grain");

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 8 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 1200);
  const before = view.public.players[0];
  const remainings = cells.map(cell => before.farm[cell].tile.Field.remaining);
  assert.deepEqual(remainings, [1, 1], "two harvests leave exactly one grain on each field");

  view = await playMinor(ctx, "C008");
  const after = view.public.players[0];
  const grown = cells.map(cell => after.farm[cell].tile.Field.remaining);
  assert.deepEqual(grown, [2, 2], "each single-good field gains 1 matching good");
  assert.equal(after.played_cards.includes("C008"), false, "C008 leaves the owner's area");
  assert.ok((await neighborHand(ctx)).includes("C008"), "C008 passes to the left neighbor");
  await saveReload(ctx, loaded => {
    assert.deepEqual(cells.map(cell => loaded.public.players[0].farm[cell].tile.Field.remaining), [2, 2]);
  });
  assert.deepEqual(errors, []);
});
