"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C048: Farmstead grants 1 food after a turn that turns an unused farm space into a field", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C048", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C048", "E2E_SETUP_C048"],
    definitions: {E2E_SETUP_C048: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C048");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C048");
  assert.ok(view.public.players[0].played_cards.includes("C048"));

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const emptyBefore = view.public.players[0].farm.filter(cell => cell.tile === "Empty").length;
  const foodBefore = view.public.players[0].supply.food;
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  const emptyAfter = view.public.players[0].farm.filter(cell => cell.tile === "Empty").length;
  assert.equal(emptyAfter, emptyBefore - 1, "plowing uses an unused farm space");
  assert.equal(view.public.players[0].supply.food, foodBefore + 1,
    "C048 grants 1 food after the turn uses an unused farm space");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C048"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
