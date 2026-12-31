"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch14.cjs");

test("C028: Teacher's Desk pays 1 food to play an occupation after Major Improvement or Renovation", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C028", {food: 20, wood: 6, clay: 6, stone: 4});
  const dummy = {id: "E2E_OCC_C028", kind: "occupation", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C028", "E2E_SETUP_C028", "E2E_OCC_C028"],
    definitions: {E2E_SETUP_C028: setup, E2E_OCC_C028: dummy},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C028");
  view = await driveQuiet(ctx, view,
    v => v.public.round >= 2 && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.legal.includes("meeting_place") &&
      !v.decision && !v.harvest);
  view = await playMinor(ctx, "C028");
  assert.ok(view.public.players[0].played_cards.includes("C028"));

  view = await driveQuiet(ctx, view,
    v => v.public.active_player === 0 && !v.decision && !v.harvest &&
      v.public.workers_placed[0] < v.public.work_quota[0] &&
      v.legal.includes("major_improvement") &&
      v.public.players[0].supply.clay >= 2, 600);
  const before = view.public.players[0];
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.equal(view.decision?.type, "after_worker_occupation",
    "the Web offers the optional occupation play after the Major Improvement action");
  assert.equal(view.decision?.source_card, "C028");
  const option = view.decision.options.find(entry => entry.card_id === "E2E_OCC_C028");
  assert.ok(option, "the printed occupation is offered");

  const answered = await api("/api/decision", {
    decision_id: view.decision.decision_id,
    choice_index: view.decision.options.indexOf(option),
  });
  const after = answered.public.players[0];
  assert.equal(answered.decision ?? null, null, "the offer is consumed");
  assert.equal(after.supply.food, before.supply.food - 1, "C028 charges 1 food");
  assert.ok(after.played_cards.includes("E2E_OCC_C028"), "the occupation is played");
  assert.ok(after.improvements.includes("fireplace2"), "the major improvement was bought");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E2E_OCC_C028"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
