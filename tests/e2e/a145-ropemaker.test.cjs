"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A145: Ropemaker gains 1 reed at the end of each harvest", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A145", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A145", "E2E_SETUP_A145"],
    definitions: {E2E_SETUP_A145: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A145");
  view = await playOccupation(ctx, "A145", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A145"));

  for (let step = 0; step < 400 && !view.harvest; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = safe(view);
    assert.ok(action, `no setup action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "reached a harvest");
  const beforeReed = view.public.players[0].supply.reed;
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.reed - beforeReed, 1, "the harvest pays 1 reed");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A145"));
    assert.equal(loaded.public.players[0].supply.reed, view.public.players[0].supply.reed);
  });
  assert.deepEqual(errors, []);
});
