"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, quiet, saveReload, setupOccupation, start,
} = require("./support/verify-batch13.cjs");

test("B153: Housemaster adds the doubled-lowest major-improvement bonus at final scoring", {
  timeout: 360000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B153", {food: 25, wood: 10, clay: 10, stone: 10, reed: 8});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["B153", "E2E_SETUP_B153"],
    definitions: {E2E_SETUP_B153: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B153");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quiet);
  view = await playOccupation(ctx, "B153");
  assert.ok(view.public.players[0].played_cards.includes("B153"));

  for (const improvement of ["fireplace2", "well"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
        v.public.active_player === 0 && !v.decision && !v.harvest, quiet, 500);
    view = await api("/api/play", {
      space: "major_improvement",
      detail: {Buy: {improvement, instant_bake: 0}},
    });
  }
  assert.deepEqual(view.public.players[0].improvements.sort(), ["fireplace2", "well"]);
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B153"));
    assert.ok(loaded.public.players[0].improvements.includes("well"));
  });

  view = await driveUntil(api, view, v => v.public.finished, quiet, 5000);
  assert.equal(view.public.finished, true);
  const categories = view.standings.scores[0].categories;
  assert.equal(categories.improvements, 5, "fireplace2 (1) + well (4) score 5 major-improvement points");
  assert.equal(categories.card_bonus, 1,
    "B153 doubles the lowest (1 -> 2), totals 6, and adds the 5+ threshold bonus of 1");
  assert.deepEqual(errors, []);
});
