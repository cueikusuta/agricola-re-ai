"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, emptyCell, fieldCount, openHand, playOccupation, richOccupation, start,
} = require("./support/verify-batch25.cjs");

// E127 勤勉な農夫 (Diligent Farmer): when played, if 3 scoring categories
// are at 4 points, may build 1 room for free.
test("E127: three maxed categories offer the optional free room", {
  timeout: 300000,
  todo: "E127のプレイ時、条件成立後に無料の部屋1つが任意選択の提示なく自動建設される(decision null)",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E127", "E2E_SETUP_E127"],
    definitions: {E2E_SETUP_E127: richOccupation("E2E_SETUP_E127", [], {grain: 10, vegetable: 5})},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E127", "E127");
  const roomsBefore = view.public.players[0].farm.filter(c => c.tile === "Room").length;
  while (fieldCount(view.public.players[0]) < 5) {
    view = await driveQuiet(api, view,
      v => v.legal.includes("farmland") && v.public.active_player === 0 &&
        v.public.workers_placed[0] < v.public.work_quota[0]);
    const cell = emptyCell(view);
    view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  }
  view = await driveQuiet(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 && !v.harvest &&
      v.hand.includes("E127") && v.public.workers_placed[0] < v.public.work_quota[0]);
  const played = await playOccupation(ctx, "E127");
  assert.ok(played.public.players[0].played_cards.includes("E127"));
  assert.ok(played.decision && played.decision.source_card === "E127",
    "the optional free room is offered as a decision");
  assert.equal(played.public.players[0].farm.filter(c => c.tile === "Room").length, roomsBefore + 1);
  assert.deepEqual(errors, []);
});
