"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCells, fields, playMinor, playOccupation, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C018: Roll-Over Plow discards a cultivated field's goods and plows one field at any time", {
  timeout: 360000,
  todo: "the Web has no control or free-action hint for C018's anytime ClearFieldAndPlow action",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C018", {food: 20, grain: 4, wood: 8}, [
    {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C018", "E2E_SETUP_C018"],
    definitions: {E2E_SETUP_C018: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C018");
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
    "three cultivated (planted) fields stand");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place") &&
      fields(v.public.players[0]).filter(cell => cell.tile.Field.crop === "grain").length >= 3, 400);
  view = await playMinor(ctx, "C018");
  assert.ok(view.public.players[0].played_cards.includes("C018"));
  assert.ok(JSON.stringify(view.free_action_hints ?? {}).includes("C018"),
    "the Web exposes C018's anytime action");
  await ctx.reload();
  const free = ctx.page.locator("#free");
  assert.equal(await free.isEnabled(), true, "the free action button is available");
  assert.deepEqual(errors, []);
});
