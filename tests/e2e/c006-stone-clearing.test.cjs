"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fields, finishHarvest, finishTurnsUntilHarvest, neighborHand, playMinor,
  playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C006: Stone Clearing puts 1 stone on each empty field and yields them at the next field phase", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C006", {food: 20}, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C006", "E2E_SETUP_C006"],
    definitions: {E2E_SETUP_C006: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C006");
  assert.equal(fields(view.public.players[0]).length, 2, "two empty fields are plowed");

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("meeting_place"), 400);
  const before = view.public.players[0];
  view = await playMinor(ctx, "C006");
  const after = view.public.players[0];
  assert.equal(after.supply.food, before.supply.food - 1, "C006 costs 1 food");
  assert.equal(after.farm.reduce((sum, cell) => sum + (cell.field_stones ?? 0), 0), 2,
    "each empty field holds 1 stone");
  assert.equal(after.played_cards.includes("C006"), false, "C006 leaves the owner's area");
  assert.ok((await neighborHand(ctx)).includes("C006"), "C006 passes to the left neighbor");

  const stoneBefore = after.supply.stone;
  view = await finishTurnsUntilHarvest(ctx, view);
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.stone, stoneBefore + 2,
    "the next field phase yields the two field stones");
  assert.equal(view.public.players[0].farm.reduce((sum, cell) => sum + (cell.field_stones ?? 0), 0), 0,
    "the field stones are cleared");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.stone, view.public.players[0].supply.stone);
  });
  assert.deepEqual(errors, []);
});
