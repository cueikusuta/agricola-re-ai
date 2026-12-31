"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);

test("A157: Bohemian gains 1 food at returning home when a Lessons space is unoccupied", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A157", {food: 30});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A157", "E2E_SETUP_A157"],
    definitions: {E2E_SETUP_A157: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A157");
  view = await playOccupation(ctx, "A157", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A157"));

  let lastRound = view.public.round;
  let lastFood = view.public.players[0].supply.food;
  let used = new Set(view.public.used || []);
  let observed = null;
  for (let step = 0; step < 400 && !observed; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;
    if (view.harvest) {
      const priorRound = lastRound;
      const priorUsed = used;
      const priorFood = lastFood;
      view = await finishHarvest(api, view);
      if (view.public.round !== priorRound) {
        if (!HARVEST_ROUNDS.has(priorRound) && !priorUsed.has("lessons") && !priorUsed.has("extra_lessons")) {
          assert.equal(view.public.players[0].supply.food - priorFood, 1);
          observed = {round: priorRound};
        }
        lastRound = view.public.round;
        lastFood = view.public.players[0].supply.food;
        used = new Set(view.public.used || []);
      }
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no setup action at round ${view.public.round}`);
    used.add(action[0]);
    view = await api("/api/play", {space: action[0], detail: action[1]});
    for (const id of view.public.used || []) used.add(id);
    if (view.public.round !== lastRound) {
      if (!HARVEST_ROUNDS.has(lastRound) && !used.has("lessons") && !used.has("extra_lessons")) {
        assert.equal(view.public.players[0].supply.food - lastFood, 1,
          "an unoccupied Lessons space grants 1 food at returning home");
        observed = {round: lastRound};
      }
      lastRound = view.public.round;
      lastFood = view.public.players[0].supply.food;
      used = new Set(view.public.used || []);
    }
  }
  assert.ok(observed, "a returning-home phase with an unoccupied Lessons space was reached");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A157"));
    assert.equal(loaded.public.players[0].supply.food, view.public.players[0].supply.food);
  });
  assert.deepEqual(errors, []);
});
