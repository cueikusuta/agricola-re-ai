"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

test("B110: Pavior adds 1 food at round start while holding at least 1 stone", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B110", {food: 20, stone: 1});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B110", "E2E_SETUP_B110"],
    definitions: {E2E_SETUP_B110: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B110");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.round === 2 &&
      v.public.workers_placed[0] === 0 && v.public.active_player === 0 &&
      !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B110");
  assert.ok(view.public.players[0].played_cards.includes("B110"));
  assert.ok(view.public.players[0].supply.stone >= 1, "1+ stone is held");

  const pick = v => {
    const space = ["clay_pit", "reed_bank", "hollow", "grain_seeds"].find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let delta = null;
  for (let step = 0; step < 30; step++) {
    if (view.public.round !== 2) break;
    assert.equal(view.decision, null);
    assert.ok(!view.harvest, "no harvest before round 3");
    const before = view.public.players[0].supply.food;
    const action = pick(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
    if (view.public.round === 3) delta = view.public.players[0].supply.food - before;
  }
  assert.equal(view.public.round, 3, "round 3 has started");
  assert.equal(delta, 1, "Pavior adds 1 food at the preparation phase end");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B110"));
  });
  assert.deepEqual(errors, []);
});
