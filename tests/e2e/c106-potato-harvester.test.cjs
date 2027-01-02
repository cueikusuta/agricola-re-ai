"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C106: Potato Harvester gains 3 food on play and 1 extra food per vegetable harvested", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C106",
    {food: 20, wood: 5, grain: 1, vegetable: 1});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C106", "E2E_SETUP_C106"],
    definitions: {E2E_SETUP_C106: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C106");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C106"),
    quietPick, 400);
  const foodBeforePlay = view.public.players[0].supply.food;
  view = await playOccupation(ctx, "C106");
  assert.ok(view.public.players[0].played_cards.includes("C106"));
  assert.equal(view.public.players[0].supply.food - foodBeforePlay, 2,
    "C106 gains 3 food less the 1-food Lessons fee");

  view = await driveUntil(api, view,
    v => v.legal.includes("farmland") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  const cell = view.detail_hints.farmland.plow_cells[0];
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("grain_utilization") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {SowDetailed: {plantings: [{cell, crop: "vegetable", extra: false}], baking: []}},
  });
  assert.equal(view.public.players[0].farm[cell].tile?.Field?.crop, "vegetable",
    "a vegetable field is planted");

  let guard = 0;
  while (!view.harvest && !view.public.finished && guard++ < 400) {
    assert.equal(view.decision, null, "no decision interrupts the setup");
    const action = quietPick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.harvest?.phase, "feeding", "the harvest reached its feeding phase");
  const beforeField = view.public.players[0].supply;
  const preview = view.harvest.preview.players[0].supply;
  assert.equal(preview.food - beforeField.food, 1,
    "C106 adds 1 food for the harvested vegetable");
  assert.equal(preview.vegetable - beforeField.vegetable, 1,
    "the vegetable field yields 1 vegetable");

  const finished = await finishHarvest(api, view);
  const after = finished.public.players[0];
  const feedingCost = (view.public.players[0].family ?? 2) * 2;
  assert.equal(after.supply.vegetable, beforeField.vegetable + 1,
    "the harvested vegetable is actually credited to the supply");
  assert.equal(after.supply.food, beforeField.food + 1 - feedingCost,
    "C106's extra food is actually credited and the 4-food meal is paid");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C106"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
    assert.equal(loaded.public.players[0].supply.vegetable, after.supply.vegetable);
  });
  assert.deepEqual(errors, []);
});
