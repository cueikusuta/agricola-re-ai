"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch20.cjs");

test("D036: Breed Registry scores 3 bonus points with at most two sheep gained and none cooked", {
  timeout: 360000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D036");
  const ctx = await start(t, {
    players: 2,
    cardIds: ["D036", "E2E_SETUP_D036"],
    definitions: {E2E_SETUP_D036: setup},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D036") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D036");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("D036") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D036");
  assert.ok(view.public.players[0].played_cards.includes("D036"));
  view = await driveUntil(api, view, v => v.public.finished, idle, 2000);
  assert.equal(view.public.finished, true);
  assert.equal(view.standings.scores[0].categories.card_bonus, 3,
    "D036 awards 3 bonus points for zero sheep gained and none cooked");
  const scores = JSON.parse(JSON.stringify(view.standings.scores[0]));
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.finished, true);
    assert.deepEqual(loaded.standings.scores[0], scores);
  });
  assert.deepEqual(errors, []);
});
