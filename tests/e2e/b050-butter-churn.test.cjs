"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B050: Butter Churn pays 1 food per 3 sheep plus 1 food per 2 cattle in every harvest", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B050", {wood: 14, food: 14});
  const animals = {
    id: "E2E_ANIM_B050", kind: "occupation", cost: [], points: 0,
    effects: [
      {OnPlayGainAnimal: {animal: "sheep", amount: 3}},
      {OnPlayGainAnimal: {animal: "cattle", amount: 2}},
    ],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B050", "E2E_SETUP_B050", "E2E_ANIM_B050"],
    definitions: {E2E_SETUP_B050: setup, E2E_ANIM_B050: animals},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B050");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2], [3, 4]]}}});
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_ANIM_B050", "lessons");
  assert.deepEqual(view.public.players[0].pastures.map(p => p.quantity), [3, 2], "3 sheep and 2 cattle are kept");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B050");
  assert.ok(view.public.players[0].played_cards.includes("B050"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  for (let step = 0; step < 80 && !view.harvest; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = safe(view) ?? idle(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "a harvest starts");
  const entryFood = view.public.players[0].supply.food;
  const family = view.public.players[0].family;
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.food, entryFood + 1 + 1 - family * 2,
    "3 sheep and 2 cattle add 2 food in the field phase, then the family eats 2 each");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B050"));
    assert.equal(loaded.standings.scores[0].categories.cards, 1);
  });
  assert.deepEqual(errors, []);
});
