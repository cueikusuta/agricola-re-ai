"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(avoid) {
  return v => {
    const space = ["fishing", "day_laborer", "grain_seeds", "meeting_place"]
      .find(id => !avoid.includes(id) && v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
}

test("B121: Geologist gains 1 clay after Forest and Reed Bank", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B121", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B121", "E2E_SETUP_B121"],
    definitions: {E2E_SETUP_B121: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B121");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick([]));
  view = await playOccupation(ctx, "B121");
  assert.ok(view.public.players[0].played_cards.includes("B121"));

  for (const space of ["forest", "reed_bank"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes(space) && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 1 && !v.decision && !v.harvest, quietPick([space]), 400);
    const clayBefore = view.public.players[0].supply.clay;
    view = await api("/api/play", {space, detail: "None"});
    assert.equal(view.public.players[0].supply.clay, clayBefore + 1,
      `Geologist adds 1 clay after using ${space}`);
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B121"));
  });
  assert.deepEqual(errors, []);
});

test("B121: Geologist adds 1 clay on Clay Pit only in 3-player games", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B121_3P", {food: 20});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B121", "E2E_SETUP_B121_3P"],
    definitions: {E2E_SETUP_B121_3P: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B121_3P");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick([]));
  view = await playOccupation(ctx, "B121");
  view = await driveUntil(api, view,
    v => v.legal.includes("clay_pit") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 1 && !v.decision && !v.harvest, quietPick(["clay_pit"]), 400);
  const base = view.public.accumulations.clay_pit;
  const clayBefore = view.public.players[0].supply.clay;
  view = await api("/api/play", {space: "clay_pit", detail: "None"});
  assert.equal(view.public.players[0].supply.clay, clayBefore + base + 1,
    "Geologist adds 1 clay on Clay Pit in a 3-player game");
  assert.deepEqual(errors, []);
});
