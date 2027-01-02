"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playMinor, playOccupation, saveReload, setupOccupation, start,
} = require("./support/verify-batch12.cjs");

function quietPick(v) {
  const space = ["day_laborer", "fishing", "reed_bank", "clay_pit", "grain_seeds"]
    .find(id => v.legal.includes(id));
  return space ? [space, "None"] : null;
}

test("C039: Studio Boat grants 1 bonus point when the Traveling Players space is used", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C039", {food: 20, wood: 3});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["C039", "E2E_SETUP_C039"],
    definitions: {E2E_SETUP_C039: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C039");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  view = await playMinor(ctx, "C039");
  assert.ok(view.public.players[0].played_cards.includes("C039"));

  view = await driveUntil(api, view,
    v => v.legal.includes("traveling_players") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest, quietPick, 400);
  const pointsBefore = view.public.players[0].bonus_points ?? 0;
  view = await api("/api/play", {space: "traveling_players", detail: "None"});
  assert.equal(view.public.players[0].bonus_points ?? 0, pointsBefore + 1,
    "C039 grants 1 bonus point for using the Traveling Players space");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C039"));
    assert.equal(loaded.public.players[0].bonus_points ?? 0, view.public.players[0].bonus_points ?? 0);
  });
  assert.deepEqual(errors, []);
});
