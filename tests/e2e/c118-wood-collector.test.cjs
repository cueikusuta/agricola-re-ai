"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch17.cjs");

const pick = view => {
  const space = ["fishing", "grain_seeds", "clay_pit", "reed_bank", "hollow", "lessons"]
    .find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C118: Wood Collector places 1 wood on each of the next 5 round spaces and collects all 5", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C118", {food: 20});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C118", "E2E_SETUP_C118"],
    definitions: {E2E_SETUP_C118: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C118");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C118"),
    pick, 400);
  view = await playOccupation(ctx, "C118");
  assert.ok(view.public.players[0].played_cards.includes("C118"));
  const firstRound = view.public.round;

  const collected = [];
  for (let step = 0; step < 700 && collected.length < 5 && !view.public.finished; step++) {
    assert.equal(view.decision, null, "no unexpected decision");
    const roundBefore = view.public.round;
    const woodBefore = view.public.players[0].supply.wood;
    if (view.harvest) {
      view = await finishHarvest(api, view);
    } else {
      const action = pick(view);
      assert.ok(action, `no action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    }
    if (view.public.round > roundBefore) {
      assert.equal(view.public.players[0].supply.wood - woodBefore, 1,
        `C118 collects 1 wood at the start of round ${view.public.round}`);
      collected.push(view.public.round);
    }
  }
  assert.deepEqual(collected, [firstRound + 1, firstRound + 2, firstRound + 3, firstRound + 4, firstRound + 5],
    "C118 collects 1 wood at each of the next 5 round starts");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C118"));
    assert.equal(loaded.public.players[0].supply.wood, view.public.players[0].supply.wood);
  });
  assert.deepEqual(errors, []);
});
