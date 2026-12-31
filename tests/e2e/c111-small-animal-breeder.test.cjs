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

test("C111: Small Animal Breeder gains 1 food at round start when food is at least the round number", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C111", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C111", "E2E_SETUP_C111"],
    definitions: {E2E_SETUP_C111: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C111");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C111"),
    pick, 400);
  view = await playOccupation(ctx, "C111");
  assert.ok(view.public.players[0].played_cards.includes("C111"));
  const foodBefore = view.public.players[0].supply.food;
  const round = view.public.round;

  for (let step = 0; step < 200 && view.public.round === round; step++) {
    assert.equal(view.decision, null, "no unexpected decision");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    const action = pick(view) ?? quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.ok(view.public.round > round, "the next round started");
  assert.equal(view.public.players[0].supply.food - foodBefore, 1,
    "C111 grants 1 food at the start of the next round");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C111"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
