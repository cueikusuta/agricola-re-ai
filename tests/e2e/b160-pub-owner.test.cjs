"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B160: Pub Owner gains 1 grain on play and 1 when Forest/Clay Pit/Reed Bank are all occupied", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B160", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B160", "E2E_SETUP_B160"],
    definitions: {E2E_SETUP_B160: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B160");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  const grainBeforePlay = view.public.players[0].supply.grain;
  view = await playOccupation(ctx, "B160");
  assert.equal(view.public.players[0].supply.grain, grainBeforePlay + 1,
    "B160 grants 1 grain on play");
  assert.ok(view.public.players[0].played_cards.includes("B160"));

  const targets = ["forest", "clay_pit", "reed_bank"];
  let triggered = 0;
  let guard = 0;
  let round = view.public.round;
  let usedThisRound = new Set(view.public.used ?? []);
  let grainAtRoundStart = view.public.players[0].supply.grain;
  while (!view.public.finished && guard++ < 400 && triggered === 0) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    if (view.public.round !== round) {
      if (targets.every(space => usedThisRound.has(space))) {
        assert.equal(view.public.players[0].supply.grain, grainAtRoundStart + 1,
          "B160 grants 1 grain when Forest, Clay Pit and Reed Bank were all occupied in the work phase");
        triggered += 1;
        break;
      }
      round = view.public.round;
      usedThisRound = new Set(view.public.used ?? []);
      grainAtRoundStart = view.public.players[0].supply.grain;
    }
    for (const space of view.public.used ?? []) usedThisRound.add(space);
    const target = targets.find(space => view.legal.includes(space) &&
      !usedThisRound.has(space));
    const action = target ? [target, "None"] : quiet(view);
    assert.ok(action, `no action at round ${round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
    if (action[0] !== "None") usedThisRound.add(action[0]);
  }
  assert.ok(triggered >= 1, "a work phase occupied Forest, Clay Pit and Reed Bank together");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B160"));
  });
  assert.deepEqual(errors, []);
});
