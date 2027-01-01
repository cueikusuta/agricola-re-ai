"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-batch17.cjs");
const {richSetup} = require("./support/verify-batch19.cjs");

test("D033: Summer House scores 2 bonus points per unused space adjacent to a stone house", {
  timeout: 300000,
}, async t => {
  const setup = richSetup("E2E_SETUP_D033");
  const ctx = await start(t, {players: 2, cardIds: ["D033", "E2E_SETUP_D033"], definitions: {E2E_SETUP_D033: setup}});
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("E2E_SETUP_D033") && !v.decision,
    idle, 300);
  view = await playOccupation(ctx, "E2E_SETUP_D033");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && v.hand.includes("D033") && !v.decision,
    idle, 300);
  view = await playMinor(ctx, "D033");
  assert.equal(view.public.players[0].house, "wood");
  assert.equal(view.standings.scores[0].categories.card_bonus, 0);
  for (const expected of ["clay", "stone"]) {
    view = await driveUntil(api, view,
      v => v.legal.includes("house_redevelopment") && v.public.active_player === 0 &&
        v.public.workers_placed[0] === 0 && !v.decision,
      idle, 400);
    view = await api("/api/play", {
      space: "house_redevelopment",
      detail: {Renovate: {bonus_improvement: null, instant_bake: 0, pastures: []}},
    });
    assert.equal(view.public.players[0].house, expected);
  }
  assert.equal(view.standings.scores[0].categories.card_bonus, 6,
    "three unused spaces adjacent to the stone house score 2 points each");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.standings.scores[0].categories.card_bonus, 6);
  });
  assert.deepEqual(errors, []);
});
