"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D142 じゃがいも植え (Potato Planter): at the end of the work phase, if the
// owner occupies Clay Pit and Reed Bank is unoccupied (or vice versa), gain
// 1 vegetable.
test("D142: occupying Clay Pit while Reed Bank is unoccupied pays 1 vegetable at round end", {
  timeout: 400000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D142", {wood: 25});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D142", "E2E_SETUP_D142"],
    definitions: {E2E_SETUP_D142: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D142"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D142");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D142") && !v.decision && !v.harvest,
    idle, 600);
  view = await playOccupation(ctx, "D142");
  assert.ok(owner(view).played_cards.includes("D142"));

  let paid = false;
  for (let roundStep = 0; roundStep < 8 && !paid && !view.public.finished; roundStep++) {
    let guard = 0;
    while (!(view.legal.includes("clay_pit") && view.public.active_player === 0 &&
      !view.decision && !view.harvest) && !view.public.finished && guard++ < 80) {
      if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
      if (view.harvest) { view = await finishHarvest(api, view); continue; }
      const action = idle(view);
      assert.ok(action, `no filler action at round ${view.public.round}`);
      view = await api("/api/play", {space: action[0], detail: "None"});
    }
    if (view.public.finished) break;
    const round = view.public.round;
    const vegBefore = owner(view).supply.vegetable;
    view = await api("/api/play", {space: "clay_pit", detail: "None"});
    for (let step = 0; step < 60 && view.public.round === round && !view.public.finished; step++) {
      if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
      if (view.harvest) { view = await finishHarvest(api, view); continue; }
      const action = idle(view);
      if (!action) break;
      view = await api("/api/play", {space: action[0], detail: "None"});
    }
    if (owner(view).supply.vegetable === vegBefore + 1) paid = true;
  }
  assert.equal(paid, true,
    "a round where Clay Pit is used and Reed Bank stays unoccupied pays 1 vegetable");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D142"));
  });
  assert.deepEqual(errors, []);
});
