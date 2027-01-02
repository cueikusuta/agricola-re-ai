"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start, quietPick, emptyCell,
  fieldCount,
} = require("./support/verify-batch16.cjs");

test("C037: Dwelling Mound costs 1 food for every new field tile placed on the farm", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C037", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C037", "E2E_SETUP_C037"],
    definitions: {E2E_SETUP_C037: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C037");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const foodBeforeCard = view.public.players[0].supply.food;
  view = await playMinor(ctx, "C037");
  assert.ok(view.public.players[0].played_cards.includes("C037"));
  assert.equal(view.public.players[0].supply.food, foodBeforeCard - 1, "C037 costs 1 food to play");
  assert.equal(view.public.players[0].card_points, 3, "C037 prints 3 points");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const foodBefore = view.public.players[0].supply.food;
  const fieldsBefore = fieldCount(view.public.players[0]);
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell: emptyCell(view)}}});
  const fieldsAfter = fieldCount(view.public.players[0]);
  assert.equal(fieldsAfter, fieldsBefore + 1, "the farmland action plowed one field");
  assert.equal(view.public.players[0].supply.food, foodBefore - 1,
    "C037 charges 1 additional food for the new field tile");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C037"));
  });
  assert.deepEqual(errors, []);
});
