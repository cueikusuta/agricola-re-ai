"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

const NEUTRAL = ["forest", "clay_pit", "reed_bank", "grain_seeds", "copse", "grove", "hollow", "resource_market"];

function neutralPick(v) {
  const space = NEUTRAL.find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C051: Fishing Net taxes another player's Fishing use by 1 food and refills 2 food at returning home", {
  timeout: 420000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C051", {food: 20, reed: 2});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C051", "E2E_SETUP_C051"],
    definitions: {E2E_SETUP_C051: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C051");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, neutralPick, 400);
  view = await playMinor(ctx, "C051");
  assert.ok(view.public.players[0].played_cards.includes("C051"));

  let tollPaid = false;
  let guard = 0;
  while (!view.public.finished && guard++ < 700 && !tollPaid) {
    if (view.harvest) { view = await finishHarvest(api, view); continue; }
    if (view.decision) throw new Error(`unexpected decision ${view.decision.type}`);
    const action = neutralPick(view);
    assert.ok(action, `no neutral action at round ${view.public.round}`);
    const marker = view.last_actions[0];
    const foodBefore = view.public.players[0].supply.food;
    view = await api("/api/play", {space: action[0], detail: "None"});
    const fresh = [];
    for (const entry of view.last_actions) {
      if (marker && JSON.stringify(entry) === JSON.stringify(marker)) break;
      fresh.push(entry);
    }
    const fishingUses = fresh.filter(entry =>
      entry.kind === "work" && entry.player !== 0 && entry.space === "fishing");
    if (fishingUses.length > 0) {
      assert.equal(view.public.players[0].supply.food, foodBefore + 1,
        "each opponent Fishing use pays the C051 toll of 1 food to the owner");
      tollPaid = true;
    }
  }
  assert.equal(tollPaid, true, "an opponent used Fishing while the owner had C051");

  const round = view.public.round;
  let guard2 = 0;
  while (view.public.round === round && guard2++ < 80) {
    if (view.harvest) {
      const before = view.public.accumulations?.fishing ?? 0;
      view = await finishHarvest(api, view);
      if (view.public.round !== round) {
        assert.ok((view.public.accumulations?.fishing ?? 0) >= before + 2,
          "the returning home phase places 2 food on Fishing after a taxed use");
        break;
      }
      continue;
    }
    assert.equal(view.decision, null);
    const action = neutralPick(view);
    assert.ok(action, `no neutral action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C051"));
  });
  assert.deepEqual(errors, []);
});
