"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

const HARVEST_ROUNDS = new Set([4, 7, 9, 11, 13, 14]);

test("A141: Turnip Farmer gains 1 vegetable at returning home when Day Labourer and Grain Seeds were both occupied", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A141", {food: 30});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A141", "E2E_SETUP_A141"],
    definitions: {E2E_SETUP_A141: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A141");
  view = await playOccupation(ctx, "A141", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A141"));

  let lastRound = view.public.round;
  let lastVeg = view.public.players[0].supply.vegetable;
  let used = new Set(view.public.used || []);
  let observed = null;
  for (let step = 0; step < 400 && !observed; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;
    if (view.harvest) {
      const priorRound = lastRound;
      const priorUsed = used;
      const priorVeg = lastVeg;
      view = await finishHarvest(api, view);
      if (view.public.round !== priorRound) {
        if (!HARVEST_ROUNDS.has(priorRound) && priorUsed.has("day_laborer") && priorUsed.has("grain_seeds")) {
          assert.equal(view.public.players[0].supply.vegetable - priorVeg, 1);
          observed = {round: priorRound};
        }
        lastRound = view.public.round;
        lastVeg = view.public.players[0].supply.vegetable;
        used = new Set(view.public.used || []);
      }
      continue;
    }
    const wanted = ["day_laborer", "grain_seeds"].find(id => view.legal.includes(id));
    const fallback = safe(view);
    const space = wanted ?? fallback?.[0] ?? view.legal[0];
    used.add(space);
    view = await api("/api/play", {space, detail: "None"});
    for (const id of view.public.used || []) used.add(id);
    if (view.public.round !== lastRound) {
      if (!HARVEST_ROUNDS.has(lastRound) && used.has("day_laborer") && used.has("grain_seeds")) {
        assert.equal(view.public.players[0].supply.vegetable - lastVeg, 1,
          "both spaces occupied at returning home grant 1 vegetable");
        observed = {round: lastRound};
      }
      lastRound = view.public.round;
      lastVeg = view.public.players[0].supply.vegetable;
      used = new Set(view.public.used || []);
    }
  }
  assert.ok(observed, "a returning-home phase with Day Labourer and Grain Seeds both occupied was reached");
  const vegAfter = view.public.players[0].supply.vegetable;
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A141"));
    assert.equal(loaded.public.players[0].supply.vegetable, vegAfter);
  });
  assert.deepEqual(errors, []);
});
