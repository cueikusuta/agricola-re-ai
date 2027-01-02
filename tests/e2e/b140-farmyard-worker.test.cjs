"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

function nonFoodPick(v) {
  const space = ["meeting_place", "reed_bank", "clay_pit", "forest", "hollow", "copse", "grove"]
    .find(id => v.legal.includes(id));
  if (space) return [space, "None"];
  if (v.legal.includes("farmland")) {
    const cell = v.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
    return cell >= 0 ? ["farmland", {Plow: {cell}}] : null;
  }
  return null;
}

test("B140: Farmyard Worker gains 2 food after a work phase that placed a new good on the farmyard", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B140", {food: 24, grain: 2});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B140", "E2E_SETUP_B140"],
    definitions: {E2E_SETUP_B140: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B140");
  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 1 && !v.decision && !v.harvest, quietPick, 400);
  const cell = view.public.players[0].farm.findIndex(cell => cell.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playOccupation(ctx, "B140");
  assert.ok(view.public.players[0].played_cards.includes("B140"));

  const harvestRounds = [4, 7, 9, 11, 14];
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      !harvestRounds.includes(v.public.round), quietPick, 500);
  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "grain", extra: false}], baking: []}},
  });
  if (view.public.round === round && !view.harvest) {
    assert.equal(view.decision, null, "no decision interrupts the round");
    const action = nonFoodPick(view);
    assert.ok(action, `no non-food action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  while (view.public.round === round) {
    assert.equal(view.decision, null, "no decision interrupts the quiet round");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(view.public.players[0].supply.food, foodBefore + 2,
    "B140 pays 2 food for the crop placed on the farmyard during the work phase");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B140"));
  });
  assert.deepEqual(errors, []);
});
