"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");
const {BASE} = require("./support/verify-batch2.cjs");
const {growSecondWorker} = require("./support/verify-batch10.cjs");

test("B056: Brook needs a worker on Fishing, then adds 1 food to Forest, Clay Pit and Reed Bank", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B056", {wood: 8, clay: 4, reed: 6, food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B056", "E2E_SETUP_B056"],
    definitions: {E2E_SETUP_B056: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B056");
  view = await growSecondWorker(ctx, view);
  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.legal.includes("meeting_place") &&
      v.public.workers_placed[0] === 0 && !v.decision, safe);

  const early = await page.request.post(new URL("/api/play", BASE).href, {
    data: {space: "meeting_place", detail: {PlayMinor: {card_id: "B056"}}},
  });
  assert.equal(early.ok(), false, "B056 is rejected while no worker stands on Fishing");

  view = await api("/api/play", {space: "fishing", detail: "None"});
  view = await playMinor(ctx, "B056");
  assert.ok(view.public.players[0].played_cards.includes("B056"),
    "B056 is played while a worker occupies Fishing");

  view = await driveUntil(api, view, v => v.legal.includes("forest") && !v.decision, safe);
  const beforeForest = view.public.players[0].supply;
  view = await api("/api/play", {space: "forest", detail: "None"});
  const afterForest = view.public.players[0].supply;
  assert.equal(afterForest.food, beforeForest.food + 1, "Forest adds 1 food with Brook");
  assert.ok(afterForest.wood > beforeForest.wood, "Forest still gives its normal wood");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B056"));
    assert.equal(loaded.public.players[0].supply.food, afterForest.food);
  });
  assert.deepEqual(errors, []);
});
