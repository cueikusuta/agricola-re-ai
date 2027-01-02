"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B158: District Manager gains 5 food after using Forest and Grove in the same work phase", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B158", {food: 20});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B158", "E2E_SETUP_B158"],
    definitions: {E2E_SETUP_B158: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B158");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B158");
  assert.ok(view.public.players[0].played_cards.includes("B158"));

  view = await driveUntil(api, view,
    v => v.public.active_player === 0 && v.legal.includes("forest") && v.legal.includes("grove") &&
      !v.decision && !v.harvest, quiet, 500);
  const foodBefore = view.public.players[0].supply.food;
  view = await api("/api/play", {space: "forest", detail: "None"});
  assert.equal(view.public.players[0].supply.food, foodBefore, "Forest alone pays no B158 food");
  assert.ok(view.legal.includes("grove"), "the owner still has a worker for Grove");
  view = await api("/api/play", {space: "grove", detail: "None"});
  assert.equal(view.public.players[0].supply.food, foodBefore + 5,
    "B158 pays 5 food after the owner used Forest and Grove in the same work phase");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B158"));
  });
  assert.deepEqual(errors, []);
});
