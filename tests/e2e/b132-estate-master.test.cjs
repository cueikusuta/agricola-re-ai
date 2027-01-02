"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

test("B132: Estate Master earns 1 bonus point per vegetable harvested when the farmyard is full", {
  timeout: 300000,
}, async t => {
  const setupA = setupOccupation("E2E_SETUP_B132_A", {food: 20, wood: 30, reed: 15});
  const setupB = setupOccupation("E2E_SETUP_B132_B", {food: 20, wood: 30, reed: 15});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B132", "E2E_SETUP_B132_A", "E2E_SETUP_B132_B"],
    definitions: {E2E_SETUP_B132_A: setupA, E2E_SETUP_B132_B: setupB},
  });
  const {api, errors} = ctx;
  let fieldCell = -1;

  function smartPick(v) {
    const player = v.public.players[0];
    const rooms = player.farm.filter(cell => cell.tile === "Room").length;
    const emptyNonField = player.farm.filter((cell, i) => cell.tile === "Empty" && i !== fieldCell).length;
    const farmFull = player.farm.every(cell => cell.tile !== "Empty" || cell.stable);
    const field = fieldCell >= 0 ? player.farm[fieldCell].tile : null;
    const planting = field && typeof field === "object" && field.Field && field.Field.crop === null;
    const cropGrowing = field && typeof field === "object" && field.Field && field.Field.crop !== null;
    if (fieldCell < 0 && v.legal.includes("farmland")) {
      const cell = player.farm.findIndex(cell => cell.tile === "Empty");
      if (cell >= 0) {
        fieldCell = cell;
        return ["farmland", {Plow: {cell}}];
      }
    }
    if (planting && player.supply.vegetable === 0 && v.legal.includes("vegetable_seeds")) {
      return ["vegetable_seeds", "None"];
    }
    if (farmFull && planting && player.supply.vegetable > 0 && v.legal.includes("grain_utilization")) {
      return ["grain_utilization", {SowDetailed: {plantings: [{cell: fieldCell, crop: "vegetable", extra: false}], baking: []}}];
    }
    if (v.legal.includes("farm_expansion") && emptyNonField > 0) {
      const cells = (v.detail_hints?.farm_expansion?.room_cells ?? []).filter(cell => cell !== fieldCell);
      const max = Math.min(cells.length, Math.floor(player.supply.wood / 5), Math.floor(player.supply.reed / 2));
      if (cells.length > 0 && max > 0) {
        return ["farm_expansion", {Build: {rooms: cells.slice(0, Math.min(3, max)), stables: []}}];
      }
    }
    const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
      .find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  }

  let view = await playOccupation(ctx, "E2E_SETUP_B132_A");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, smartPick, 600);
  view = await playOccupation(ctx, "E2E_SETUP_B132_B");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, smartPick, 600);
  view = await playOccupation(ctx, "B132");
  assert.ok(view.public.players[0].played_cards.includes("B132"));

  let guard = 0;
  let sawBonus = false;
  while (!view.public.finished && guard++ < 900) {
    assert.equal(view.decision, null, "no unexpected decision during the game");
    if (view.harvest) {
      const farmFull = view.public.players[0].farm.every(cell => cell.tile !== "Empty" || cell.stable);
      const fieldTile = view.public.players[0].farm[fieldCell]?.tile;
      const vegetableGrowing = fieldTile && typeof fieldTile === "object" && fieldTile.Field && fieldTile.Field.crop === "vegetable";
      view = await finishHarvest(api, view);
      if (farmFull && vegetableGrowing) {
        assert.equal(view.standings.scores[0].categories.bonus_points, 1,
          "B132 awards 1 bonus point for the harvested vegetable");
        sawBonus = true;
        break;
      }
      continue;
    }
    const action = smartPick(view);
    assert.ok(action, `no action at round ${view.public.round} legal=${view.legal.join(",")}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(sawBonus, true, "a full-farm vegetable harvest was reached");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B132"));
  });
  assert.deepEqual(errors, []);
});
