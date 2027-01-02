"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B039: Loom turns 4 sheep into 2 food at harvest and scores 1 bonus point per 3 sheep", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B039", {wood: 14, food: 14});
  const second = {
    id: "E2E_OCC_B039", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGain: {good: "grain", amount: 1}}],
  };
  const sheep = {
    id: "E2E_SHEEP_B039", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 4}}],
  };
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B039", "E2E_SETUP_B039", "E2E_OCC_B039", "E2E_SHEEP_B039"],
    definitions: {E2E_SETUP_B039: setup, E2E_OCC_B039: second, E2E_SHEEP_B039: sheep},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B039");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_OCC_B039", "lessons");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "E2E_SHEEP_B039", "lessons");
  assert.equal(view.public.players[0].pastures[0].quantity, 4, "four sheep kept");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B039");
  assert.ok(view.public.players[0].played_cards.includes("B039"));
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");
  assert.equal(view.standings.scores[0].categories.card_bonus, 1, "1 bonus point for 3 sheep");

  for (let step = 0; step < 80 && !view.harvest; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = safe(view) ?? idle(view);
    assert.ok(action, `no legal action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "the round 4 harvest starts");
  const entryFood = view.public.players[0].supply.food;
  const family = view.public.players[0].family;
  view = await finishHarvest(api, view);
  assert.equal(view.public.players[0].supply.food, entryFood + 2 - family * 2,
    "4 sheep pay 2 food in the field phase, then the family eats 2 each");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B039"));
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 1);
  });
  assert.deepEqual(errors, []);
});
