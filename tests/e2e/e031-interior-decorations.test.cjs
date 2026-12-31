"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E031 室内装飾品 (Interior Decorations): after an improvement is played or
// a build happens, the owner may put 1 reed on the card for 1 bonus point
// (up to the number of rooms).
test("E031: playing a later improvement puts a reed on the card and adds 1 bonus point", {
  timeout: 400000,
}, async t => {
  const minor = {id: "E2E_MINOR_E031", kind: "minor_improvement", cost: [], points: 0, effects: []};
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E031", "E2E_SETUP_E031", "E2E_MINOR_E031"],
    definitions: {E2E_SETUP_E031: richSetup("E2E_SETUP_E031"), E2E_MINOR_E031: minor},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E031"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E031");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E031") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E031");
  assert.ok(owner(view).played_cards.includes("E031"));
  const bonusBefore = view.standings.scores[0].categories.bonus_points;

  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E2E_MINOR_E031") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E2E_MINOR_E031");
  const reed = view.public.card_accumulations?.["0"]?.E031?.reed ?? 0;
  assert.equal(reed, 1, "one reed is on E031 after the second improvement");
  assert.equal(view.standings.scores[0].categories.bonus_points, bonusBefore + 1,
    "the placed reed adds 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E031"));
    assert.equal(loaded.public.card_accumulations?.["0"]?.E031?.reed ?? 0, 1);
  });
  assert.deepEqual(errors, []);
});
