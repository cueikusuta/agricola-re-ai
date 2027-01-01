"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B045: Strawberry Patch needs 2 vegetable fields and puts 1 food on the next 3 round spaces", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B045", {wood: 4, food: 10, vegetable: 4}, [
    {OnPlayPlowField: {fields: 2, adjacent: false, vegetable_only: false}},
  ]);
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B045", "E2E_SETUP_B045"],
    definitions: {E2E_SETUP_B045: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B045");
  const fields = view.public.players[0].farm
    .map((cell, index) => typeof cell.tile === "object" && cell.tile.Field ? index : -1)
    .filter(index => index >= 0);
  assert.equal(fields.length, 2, "two fields are plowed");

  view = await driveUntil(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) && v.public.workers_placed[0] === 0, safe);
  const sowSpace = view.legal.includes("grain_utilization") ? "grain_utilization" : "cultivation";
  view = await api("/api/play", {
    space: sowSpace,
    detail: {Sow: {plantings: fields.map(cell => ({cell, crop: "vegetable", extra: false})), bake: 0}},
  });
  const vegetableFields = view.public.players[0].farm
    .filter(cell => typeof cell.tile === "object" && cell.tile.Field && cell.tile.Field.crop === "vegetable").length;
  assert.equal(vegetableFields, 2, "two vegetable fields stand");

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  const wood = view.public.players[0].supply.wood;
  view = await playMinor(ctx, "B045");
  assert.ok(view.public.players[0].played_cards.includes("B045"));
  assert.equal(view.public.players[0].supply.wood, wood - 1, "pays 1 wood");
  assert.equal(view.standings.scores[0].categories.cards, 2, "printed 2 points");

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
  assert.equal(collected.length, 3, "three consecutive round spaces collect 1 food each");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B045"));
    assert.equal(loaded.standings.scores[0].categories.cards, 2);
  });
  assert.deepEqual(errors, []);
});
