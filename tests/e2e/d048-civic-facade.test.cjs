"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D048 市民のはりぼて (Civic Facade): before each round starts, if the hand
// holds more occupations than minor improvements, gain 1 food.
test("D048: round start pays 1 food when the hand has more occupations than minor improvements", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D048");
  const fillerMinor = {id: "E2E_MINOR_D048", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D048", "E2E_SETUP_D048", "E2E_MINOR_D048"],
    definitions: {E2E_SETUP_D048: setup, E2E_MINOR_D048: fillerMinor},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D048"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D048");
  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0,
    idle, 600);
  const roomCell = view.detail_hints.farm_expansion.room_cells[0];
  view = await api("/api/play", {
    space: "farm_expansion",
    detail: {Build: {rooms: [roomCell], stables: []}},
  });
  assert.equal(owner(view).farm.filter(cell => cell.tile === "Room").length, 3,
    "the third room satisfies the 3-room prerequisite");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E2E_MINOR_D048") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E2E_MINOR_D048");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D048") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "D048");
  assert.ok(owner(view).played_cards.includes("D048"));

  const round = view.public.round;
  let beforeHarvestFood = owner(view).supply.food;
  const choose = v => {
    const space = ["forest", "clay_pit", "reed_bank", "hollow", "copse", "grove"]
      .find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let feed = 0;
  for (let step = 0; step < 100 && view.public.round === round; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.harvest) {
      beforeHarvestFood = owner(view).supply.food;
      feed = view.harvest.preview.players[0].family * 2;
      view = await finishHarvest(api, view);
      continue;
    }
    const action = choose(view);
    assert.ok(action, `no filler action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.equal(view.public.round, round + 1, "the round advanced");
  assert.equal(owner(view).supply.food, beforeHarvestFood - feed + 1,
    "D048 pays exactly 1 food at the round start");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D048"));
    assert.equal(loaded.public.players[0].supply.food, owner(view).supply.food);
  });
  assert.deepEqual(errors, []);
});
