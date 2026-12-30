"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, saveReload, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

const pick = view => {
  const space = ["fishing", "grain_seeds", "clay_pit", "reed_bank", "hollow"]
    .find(id => view.legal.includes(id));
  return space ? [space, "None"] : null;
};

test("C118: Wood Collector places 1 wood on each of the next 5 round spaces", {
  timeout: 240000,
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

  const round = view.public.round;
  let checked = false;
  let woodBeforeLastAction = view.public.players[0].supply.wood;
  for (let step = 0; step < 200 && view.public.round === round; step++) {
    assert.equal(view.decision, null, "no unexpected decision at round start");
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    woodBeforeLastAction = view.public.players[0].supply.wood;
    const action = pick(view) ?? quietPick(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
    if (view.public.round > round) {
      assert.equal(view.public.players[0].supply.wood - woodBeforeLastAction, 1,
        "the round-start collection gains 1 wood from C118");
      checked = true;
    }
  }
  assert.ok(checked, "the next round started");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C118"));
    assert.equal(loaded.public.players[0].supply.wood, view.public.players[0].supply.wood);
  });
  assert.deepEqual(errors, []);
});
