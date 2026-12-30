"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {chooseAvoiding, readGame} = require("./support/verify-batch10.cjs");

test("B061: Three-Field Rotation needs 3 occupations and gains 3 food at harvest with mixed fields", {
  timeout: 300000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_B061", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGain: {good: "food", amount: 20}},
      {OnPlayGain: {good: "food", amount: 20}},
      {OnPlayGain: {good: "grain", amount: 1}},
      {OnPlayGain: {good: "vegetable", amount: 1}},
      {OnPlayPlowField: {fields: 3, adjacent: false, vegetable_only: false}},
      {OnPlaySowCrop: {crop: "grain", max_fields: 1}},
      {OnPlaySowCrop: {crop: "vegetable", max_fields: 1}},
    ],
  };
  const second = setupOccupation("E2E_OCC_B061_1", {});
  const third = setupOccupation("E2E_OCC_B061_2", {});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B061", "E2E_SETUP_B061", "E2E_OCC_B061_1", "E2E_OCC_B061_2"],
    definitions: {E2E_SETUP_B061: setup, E2E_OCC_B061_1: second, E2E_OCC_B061_2: third},
  });
  const {api, errors} = ctx;
  let view = await api("/api/play", {
    space: "lessons", detail: {PlayOccupation: {card_id: "E2E_SETUP_B061"}},
  });
  const fields = view.public.players[0].farm.filter(cell =>
    cell.tile && typeof cell.tile === "object" && cell.tile.Field);
  assert.equal(fields.length, 3, "three fields are plowed");
  const crops = fields.map(cell => cell.tile.Field?.crop ?? cell.tile.Field).map(String);
  assert.ok(crops.some(crop => crop.includes("Grain") || crop === "grain"), "one grain field");
  assert.ok(crops.some(crop => crop.includes("Vegetable") || crop === "vegetable"), "one vegetable field");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await api("/api/play", {
    space: "lessons", detail: {PlayOccupation: {card_id: "E2E_OCC_B061_1"}},
  });
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await api("/api/play", {
    space: "lessons", detail: {PlayOccupation: {card_id: "E2E_OCC_B061_2"}},
  });
  assert.equal(view.public.players[0].played_cards.length, 3, "three occupations are in play");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B061");
  assert.ok(view.public.players[0].played_cards.includes("B061"));

  const choose = chooseAvoiding(["farmland", "grain_seeds"]);
  for (let step = 0; step < 300 && !view.harvest && !view.public.finished; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = choose(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "the harvest round starts");
  const entry = view.public.players[0].supply.food;
  const family = view.public.players[0].family;
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.food, entry + 3 - family * 2,
    "the harvest field phase gains 3 food, then the family eats");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B061"));
  });
  const game = await readGame(ctx);
  assert.ok(game.public.players[0].played_cards.includes("B061"));
  assert.deepEqual(errors, []);
});
