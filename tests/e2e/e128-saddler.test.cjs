"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, fieldCount, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E128 馬具屋 (Saddler): each time the owner builds a major improvement,
// may pay 1 food to plow 1 field.
test("E128: building a major improvement offers the optional 1-food plow", {
  timeout: 300000,
  todo: "E128の大進歩建設後、任意の「食料1を払って畑1を耕す」選択が提示されず食料-1と畑+1が自動適用される",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E128", "E2E_SETUP_E128"],
    definitions: {E2E_SETUP_E128: richOccupation("E2E_SETUP_E128")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E128", "E128");
  view = await playOccupation(ctx, "E128");
  assert.ok(view.public.players[0].played_cards.includes("E128"));
  view = await driveQuiet(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const foodBefore = view.public.players[0].supply.food;
  const fieldsBefore = fieldCount(view.public.players[0]);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.decision && view.decision.source_card === "E128",
    "the optional 1-food plow is offered after the major improvement");
  assert.equal(view.public.players[0].supply.food, foodBefore);
  assert.equal(fieldCount(view.public.players[0]), fieldsBefore);
  assert.deepEqual(errors, []);
});
