"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];
const isField = cell => cell.tile === "Field" ||
  (cell.tile && typeof cell.tile === "object" && Object.prototype.hasOwnProperty.call(cell.tile, "Field"));

// E061 揚げ床 (Raised Bed): cost 2 clay + 2 stone, prerequisite 2 grain fields,
// 1 printed point. At the start of each harvest, gain 4 food.
test("E061: with two grain fields the card pays 4 food at each harvest start", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E061", "E2E_SETUP_E061"],
    definitions: {E2E_SETUP_E061: richOccupation("E2E_SETUP_E061")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E061"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E061");

  for (let fields = 0; fields < 2; fields++) {
    view = await driveUntil(api, view,
      v => v.legal.includes("farmland") && v.public.active_player === 0 &&
        !v.decision && !v.harvest,
      idle, 600);
    const cell = owner(view).farm.findIndex(item => item.tile === "Empty" && !item.stable);
    assert.ok(cell >= 0, "an empty farmyard cell is available to plow");
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  view = await driveUntil(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) &&
      v.public.active_player === 0 && !v.decision && !v.harvest &&
      owner(v).supply.grain >= 2,
    idle, 700);
  const fieldCells = owner(view).farm
    .map((cell, index) => isField(cell) ? index : -1).filter(index => index >= 0);
  assert.equal(fieldCells.length, 2, "two plowed fields exist");
  view = await api("/api/play", {
    space: "grain_utilization",
    detail: {Sow: {plantings: fieldCells.map(cell => ({cell, crop: "grain", extra: false})), bake: 0}},
  });

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E061"),
    idle, 700);
  const before = owner(view).supply;
  view = await playMinor(ctx, "E061");
  assert.ok(owner(view).played_cards.includes("E061"));
  assert.equal(owner(view).supply.clay, before.clay - 2, "pays 2 clay");
  assert.equal(owner(view).supply.stone, before.stone - 2, "pays 2 stone");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  const foodBeforeHarvest = owner(view).supply.food;
  for (let step = 0; step < 40 && !view.harvest; step++) {
    const action = idle(view);
    assert.ok(action, "a filler action exists");
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  assert.equal(view.harvest.preview.players[0].supply.food, foodBeforeHarvest + 4,
    "the harvest start grants exactly 4 food");
  const after = await finishHarvest(api, view);
  assert.ok(after.public.players[0].supply.food >= foodBeforeHarvest + 4 - 4,
    "the harvest resolves");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E061"));
  });
  assert.deepEqual(errors, []);
});
