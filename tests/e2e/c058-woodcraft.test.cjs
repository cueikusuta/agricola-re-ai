"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C058: Woodcraft grants 1 food after using a wood accumulation space with at most 5 wood", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C058", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C058", "E2E_SETUP_C058"],
    definitions: {E2E_SETUP_C058: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C058");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C058");
  assert.ok(view.public.players[0].played_cards.includes("C058"));

  view = await driveUntil(api, view,
    v => v.legal.includes("forest") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const foodBefore = view.public.players[0].supply.food;
  const woodBefore = view.public.players[0].supply.wood;
  view = await api("/api/play", {space: "forest", detail: "None"});
  const woodAfter = view.public.players[0].supply.wood;
  assert.ok(woodAfter > woodBefore, "the forest adds wood to the supply");
  if (woodAfter <= 5) {
    assert.equal(view.public.players[0].supply.food, foodBefore + 1,
      "C058 grants 1 food when the wood stock is at most 5");
  } else {
    assert.equal(view.public.players[0].supply.food, foodBefore,
      "C058 grants no food when the wood stock exceeds 5");
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C058"));
  });
  assert.deepEqual(errors, []);
});
