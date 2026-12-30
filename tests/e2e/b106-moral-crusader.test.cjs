"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch11.cjs");

// Known gap: B106's printed text triggers when the owner is about to receive
// goods from upcoming round spaces (e.g. B060 Brewing Water's scheduled food).
// The engine handler only inspects `public.accumulations` for revealed round
// card spaces, which card-scheduled round-space deliveries never populate, so
// B106 pays nothing at the round start where B060's food is collected.
test("B106: Moral Crusader gains 1 food at a round start that has goods on the round space", {
  timeout: 180000,
  todo: "B106 never fires for goods scheduled on round spaces (B060 scheduled food collected, no +1 food)",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B106", {food: 20, grain: 4});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B106", "B060", "E2E_SETUP_B106"],
    definitions: {E2E_SETUP_B106: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B106");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, safe);
  view = await playOccupation(ctx, "B106");
  assert.ok(view.public.players[0].played_cards.includes("B106"));

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision, safe);
  view = await playMinor(ctx, "B060");
  view = await driveUntil(api, view,
    v => v.legal.includes("fishing") && v.public.workers_placed[0] === 1 &&
      v.public.active_player === 0 && !v.decision, safe);
  view = await api("/api/play", {space: "fishing", detail: "None"});
  assert.equal(view.decision?.type, "after_worker_optional", "B060 offer appears on Fishing");
  const foodBefore = view.public.players[0].supply.food;
  const roundBefore = view.public.round;
  view = await api("/api/decision", {decision_id: view.decision.decision_id, confirmed: true});
  assert.equal(view.public.round, roundBefore + 1, "the next round starts after resolving the last action");
  const delta = view.public.players[0].supply.food - foodBefore;
  assert.equal(delta, 2,
    "the scheduled food (+1) is collected and Moral Crusader adds its +1 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B106"));
  });
  assert.deepEqual(errors, []);
});
