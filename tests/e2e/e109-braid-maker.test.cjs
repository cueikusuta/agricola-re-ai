"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E109 編みひも作り (Braid Maker): once per harvest may exchange 1 reed for
// 2 food; may build Basketry for 1 reed + 1 stone on either action.
test("E109: the harvest feeding form offers the 1 reed for 2 food exchange", {
  timeout: 300000,
  todo: "E109の収穫給餌フォームに任意の「葦1→食料2」交換(spend_choices)が表示されず、feeding_hintsにも選択肢が無い",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E109", "E2E_SETUP_E109"],
    definitions: {E2E_SETUP_E109: richOccupation("E2E_SETUP_E109")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E109", "E109");
  view = await playOccupation(ctx, "E109");
  assert.ok(view.public.players[0].played_cards.includes("E109"));
  view = await driveQuiet(api, view, v => !!v.harvest);
  assert.equal(view.harvest.phase, "feeding");
  const choices = view.feeding_hints?.spend_choices || view.harvest.preview?.feeding_hints?.spend_choices || [];
  assert.ok(choices.some(choice => choice.card_id === "E109"),
    "the harvest feeding form offers the E109 reed-to-2-food exchange");
  assert.deepEqual(errors, []);
});
