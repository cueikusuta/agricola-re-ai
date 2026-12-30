"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveQuiet, fieldCells, fields, finishTurnsUntilHarvest, playOccupation,
  setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("B165: Game Provider offers the pre-harvest grain-for-boar exchange", {
  timeout: 360000,
  todo: "the Web harvest editor has no control for B165's b165_grain_fields choice",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B165", {food: 20, grain: 6}, [
    {OnPlayPlowField: {fields: 4, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B165", "E2E_SETUP_B165"],
    definitions: {E2E_SETUP_B165: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B165");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("lessons") &&
      !v.decision && !v.harvest);
  view = await playOccupation(ctx, "B165");
  assert.ok(view.public.players[0].played_cards.includes("B165"));

  view = await driveQuiet(ctx, view,
    v => v.public.round >= 3 && v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("grain_utilization"));
  const cells = fieldCells(view.public.players[0]);
  assert.ok(cells.length >= 4, "four fields stand empty before the sow");
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: cells.slice(0, 4).map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });
  assert.ok(fields(view.public.players[0]).every(cell => cell.tile.Field.crop === "grain"),
    "four grain fields stand before the harvest");

  const boarsBefore = animalCount(view.public.players[0], "boar");
  view = await finishTurnsUntilHarvest(ctx, view);
  assert.ok(view.harvest, "the harvest begins");
  assert.ok(
    view.decision?.source_card === "B165" || view.feeding_hints?.b165_grain_fields !== undefined,
    "the Web offers the printed B165 pre-harvest grain-for-boar choice",
  );
  assert.equal(animalCount(view.public.players[0], "boar"), boarsBefore,
    "no boar is granted without the player choosing the exchange");
  assert.deepEqual(errors, []);
});
