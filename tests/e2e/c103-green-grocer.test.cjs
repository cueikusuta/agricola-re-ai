"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const pick = view => {
  const space = ["clay_pit", "reed_bank", "forest", "copse", "grove", "hollow"]
    .find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C103: Green Grocer applies one start-of-round exchange each round", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C103", {food: 20, grain: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C103", "E2E_SETUP_C103"],
    definitions: {E2E_SETUP_C103: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C103");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C103"),
    pick, 400);
  view = await playOccupation(ctx, "C103");
  assert.ok(view.public.players[0].played_cards.includes("C103"));

  const round = view.public.round;
  const foodBefore = view.public.players[0].supply.food;
  const grainBefore = view.public.players[0].supply.grain;
  for (let step = 0; step < 200 && view.public.round === round; step++) {
    assert.equal(view.decision, null, "no unexpected decision at round start");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = pick(view) ?? quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round > round, "the next round started");
  assert.equal(view.public.players[0].supply.grain - grainBefore, 1,
    "the round-start exchange gains 1 grain");
  assert.equal(foodBefore - view.public.players[0].supply.food, 2,
    "the round-start exchange pays 2 food");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C103"));
    assert.equal(loaded.public.players[0].supply.grain, view.public.players[0].supply.grain);
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
