"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C121: Clay Kneader gains 1 wood and 2 clay on play and 1 clay after Grain Seeds", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C121",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C121", "E2E_SETUP_C121"],
    definitions: {E2E_SETUP_C121: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C121");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C121"),
    quietPick, 400);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "C121");
  assert.ok(view.public.players[0].played_cards.includes("C121"));
  assert.equal(view.public.players[0].supply.wood - before.wood, 1, "1 wood gained on play");
  assert.equal(view.public.players[0].supply.clay - before.clay, 2, "2 clay gained on play");

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  const clayBefore = view.public.players[0].supply.clay;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});
  assert.equal(view.public.players[0].supply.clay - clayBefore, 1,
    "1 clay gained after Grain Seeds");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C121"));
    assert.equal(loaded.public.players[0].supply.clay, view.public.players[0].supply.clay);
  });
  assert.deepEqual(errors, []);
});
