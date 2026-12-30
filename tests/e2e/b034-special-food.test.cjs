"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("B034: Special Food scores the animals kept from the first accumulation take after playing", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B034", {wood: 12, food: 10});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B034", "E2E_SETUP_B034"],
    definitions: {E2E_SETUP_B034: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B034");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B034");
  assert.ok(view.public.players[0].played_cards.includes("B034"));

  view = await driveUntil(api, view, v => v.legal.includes("fencing"), safe);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});

  view = await driveUntil(api, view,
    v => v.legal.includes("sheep_market") && (v.public.animal_accumulations?.sheep_market ?? 0) >= 2, safe);
  const sheep = view.public.animal_accumulations.sheep_market;
  assert.equal(view.standings.scores[0].categories.bonus_points, 0, "no bonus before taking animals");
  view = await api("/api/play", {
    space: "sheep_market",
    detail: {Animals: {animal: "sheep", to_pastures: [[0, sheep]], to_stables: [], pet: false, cook: 0, discard: 0, to_cards: []}},
  });
  assert.equal(view.public.players[0].pastures[0].quantity, sheep, "all sheep are kept");
  assert.equal(view.standings.scores[0].categories.bonus_points, sheep,
    "one bonus point per accommodated animal");

  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.bonus_points, sheep);
    assert.ok(loaded.public.players[0].played_cards.includes("B034"));
  });
  assert.deepEqual(errors, []);
});
