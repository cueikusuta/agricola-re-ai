"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  RENOVATE, driveQuiet, finishHarvest, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E099 無関心な親 (Uncaring Parents): at the end of each harvest, +1 bonus
// point while living in a stone house.
test("E099: a stone house earns 1 bonus point at the end of harvest", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E099", "E2E_SETUP_E099"],
    definitions: {E2E_SETUP_E099: richOccupation("E2E_SETUP_E099")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E099", "E099");
  view = await playOccupation(ctx, "E099");
  assert.ok(view.public.players[0].played_cards.includes("E099"));
  for (const house of ["clay", "stone"]) {
    view = await driveQuiet(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0]);
    view = await api("/api/play", {space: "house_redevelopment", detail: RENOVATE});
    assert.equal(view.public.players[0].house, house);
  }
  const bonusBefore = view.standings.scores[0].categories.bonus_points;
  view = await driveQuiet(api, view, v => !!v.harvest);
  view = await finishHarvest(api, view);
  assert.equal(view.standings.scores[0].categories.bonus_points, bonusBefore + 1,
    "the stone house earns 1 bonus point at the end of harvest");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E099"));
    assert.equal(loaded.standings.scores[0].categories.bonus_points, bonusBefore + 1);
  });
  assert.deepEqual(errors, []);
});
