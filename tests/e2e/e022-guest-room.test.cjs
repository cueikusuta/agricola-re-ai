"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richSetup, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E022 ゲストルーム (Guest Room): on play any number of food is put on the
// card; once per round 1 food from the card places 1 person from the supply.
test("E022: playing the card opens the choose-gain offer for food on the card", {
  timeout: 300000,
  todo: "E022 のプレイ時『食料を好きな数このカードに置く』ChooseGain が Web に提示されず decision null のまま",
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E022", "E2E_SETUP_E022"],
    definitions: {E2E_SETUP_E022: richSetup("E2E_SETUP_E022", {wood: 14, reed: 10})},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E022"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E022");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E022") && !v.decision && !v.harvest,
    idle, 600);
  view = await playMinor(ctx, "E022");
  assert.ok(owner(view).played_cards.includes("E022"));
  assert.equal(view.decision?.type, "choose_gain",
    "the on-play food placement offer is presented in the Web");
  assert.deepEqual(errors, []);
});
