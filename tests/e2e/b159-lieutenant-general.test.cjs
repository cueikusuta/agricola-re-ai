"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quietExcept, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B159: Lieutenant General gains 1 food when another player places an adjacent field", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B159", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B159", "E2E_SETUP_B159"],
    definitions: {E2E_SETUP_B159: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B159");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietExcept());
  view = await playOccupation(ctx, "B159");
  assert.ok(view.public.players[0].played_cards.includes("B159"));

  const choose = v => {
    const space = ["forest", "clay_pit", "reed_bank", "grain_seeds", "copse", "grove", "hollow", "resource_market"]
      .find(id => v.legal.includes(id));
    return space ? [space, "None"] : null;
  };
  let triggered = 0;
  let guard = 0;
  while (!view.public.finished && guard++ < 500 && triggered === 0) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = choose(view);
    assert.ok(action, `no quiet action at round ${view.public.round}`);
    const marker = view.last_actions[0];
    const foodBefore = view.public.players[0].supply.food;
    view = await api("/api/play", {space: action[0], detail: "None"});
    const fresh = [];
    for (const entry of view.last_actions) {
      if (marker && JSON.stringify(entry) === JSON.stringify(marker)) break;
      fresh.push(entry);
    }
    const farmland = fresh.filter(entry =>
      entry.kind === "work" && entry.player !== 0 && entry.space === "farmland");
    if (farmland.length > 0 && view.public.players[0].supply.food > foodBefore) {
      assert.equal(view.public.players[0].supply.food, foodBefore + 1,
        "B159 pays exactly 1 food for the other player's adjacent field placement");
      triggered += 1;
    }
  }
  assert.ok(triggered >= 1, "another player placed an adjacent field while the owner had B159");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B159"));
  });
  assert.deepEqual(errors, []);
});
