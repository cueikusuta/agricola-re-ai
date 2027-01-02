"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B043: Chophouse pays 2 wood and places 1 food on the 3 round spaces after a Grain Seeds use", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B043", {wood: 4, food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B043", "E2E_SETUP_B043"],
    definitions: {E2E_SETUP_B043: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B043");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const wood = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "meeting_place", detail: {PlayMinorChoice: {card_id: "B043", option: 0}}});
  assert.ok(view.public.players[0].played_cards.includes("B043"));
  assert.equal(view.public.players[0].supply.wood, wood - 2, "pays 2 wood for the played option");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("grain_seeds") && v.public.workers_placed[0] === 0, safe);
  const useRound = view.public.round;
  view = await api("/api/play", {space: "grain_seeds", detail: "None"});

  const collected = [];
  let lastRound = view.public.round;
  let lastFood = view.public.players[0].supply.food;
  for (let step = 0; step < 200 && collected.length < 3; step++) {
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.finished) break;
    if (view.harvest) {
      const family = view.public.players[0].family;
      const before = view.public.players[0].supply.food;
      view = await finishHarvest(api, view);
      const after = view.public.players[0].supply.food;
      assert.equal(after, before + 1 - family * 2, "the next round's scheduled food is collected before feeding");
      collected.push(view.public.round);
      lastRound = view.public.round;
      lastFood = after;
      continue;
    }
    if (view.public.round !== lastRound) {
      assert.equal(view.public.players[0].supply.food, lastFood + 1,
        `round ${view.public.round} collects its scheduled food`);
      collected.push(view.public.round);
      lastRound = view.public.round;
      lastFood = view.public.players[0].supply.food;
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no non-food action left at round ${view.public.round}`);
    const before = view.public.players[0].supply.food;
    view = await api("/api/play", {space: action[0], detail: action[1]});
    if (view.public.round === lastRound) assert.equal(view.public.players[0].supply.food, before, `${action[0]} adds no food`);
  }
  assert.deepEqual(collected, [useRound + 1, useRound + 2, useRound + 3],
    "three consecutive round spaces carry the 1 food each");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B043"));
    assert.equal(loaded.standings.scores[0].categories.cards, 1);
  });
  assert.deepEqual(errors, []);
});
