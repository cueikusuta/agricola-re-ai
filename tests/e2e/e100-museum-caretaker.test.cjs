"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E100 博物館の館長 (Museum Caretaker): at the start of each work phase,
// with at least 1 each of wood, clay, reed, stone, grain and vegetable,
// gain 1 bonus point.
test("E100: holding all six goods scores 1 bonus point at the next work phase start", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E100", "E2E_SETUP_E100"],
    definitions: {E2E_SETUP_E100: richOccupation("E2E_SETUP_E100")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E100", "E100");
  const bonusBefore = view.standings.scores[0].categories.bonus_points;
  view = await playOccupation(ctx, "E100");
  assert.ok(view.public.players[0].played_cards.includes("E100"));
  const round = view.public.round;
  view = await driveQuiet(api, view, v => v.public.round > round);
  assert.equal(view.standings.scores[0].categories.bonus_points, bonusBefore + 1,
    "the next work phase start awards 1 bonus point");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E100"));
    assert.equal(loaded.standings.scores[0].categories.bonus_points, bonusBefore + 1);
  });
  assert.deepEqual(errors, []);
});
