"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E110 歯医者 (Dentist): at the start of each harvest may place 1 wood on
// this card; each feeding phase gains 1 food per wood on the card.
test("E110: the harvest start offers placing 1 wood on the card and feeds from it", {
  timeout: 300000,
  todo: "E110の収穫開始時の任意「ストックからカード上に木1を置く」提示が無く、給餌フェイズの木1につき食料1も反映されない",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E110", "E2E_SETUP_E110"],
    definitions: {E2E_SETUP_E110: richOccupation("E2E_SETUP_E110")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E110", "E110");
  view = await playOccupation(ctx, "E110");
  assert.ok(view.public.players[0].played_cards.includes("E110"));
  view = await driveQuiet(api, view, v => !!v.harvest);
  assert.equal(view.harvest.phase, "feeding");
  assert.ok(view.decision && view.decision.source_card === "E110",
    "the harvest start offers the optional wood-on-card placement");
  assert.deepEqual(errors, []);
});
