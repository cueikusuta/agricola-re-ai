"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, plainOccupation, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E101 はみだし者 (Blighter): when played, score 1 bonus point per unstarted
// stage; the owner can no longer play any occupation for the rest of the game.
test("E101: playing Blighter scores 5 for the unstarted stages and blocks later occupations", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E101", "E2E_SETUP_E101", "E2E_OCC_E101"],
    definitions: {
      E2E_SETUP_E101: richOccupation("E2E_SETUP_E101"),
      E2E_OCC_E101: plainOccupation("E2E_OCC_E101"),
    },
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E101", "E101");
  const bonusBefore = view.standings.scores[0].categories.bonus_points;
  view = await playOccupation(ctx, "E101");
  assert.ok(view.public.players[0].played_cards.includes("E101"));
  assert.equal(view.standings.scores[0].categories.bonus_points, bonusBefore + 5,
    "round 2 has all five stages unstarted");
  const playedRound = view.public.round;
  view = await driveQuiet(api, view, v => v.public.round > playedRound);
  assert.ok(view.hand.includes("E2E_OCC_E101"), "the second occupation stays in hand");
  await assert.rejects(
    () => api("/api/play", {space: "lessons", detail: {PlayOccupation: {card_id: "E2E_OCC_E101"}}}),
    "Blighter forbids every later occupation");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E101"));
    assert.equal(loaded.standings.scores[0].categories.bonus_points, bonusBefore + 5);
    assert.ok(loaded.hand.includes("E2E_OCC_E101"));
  });
  assert.deepEqual(errors, []);
});
