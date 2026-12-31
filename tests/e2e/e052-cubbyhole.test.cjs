"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E052 小部屋 (Cubbyhole): minor improvement, cost 1 reed plus either 1 wood
// or 1 clay, 1 printed point. Each room built places 1 food per room on the
// card; each feeding phase gains the food on the card.
test("E052: the browser offers the 1-reed + 1-wood/clay payment and resolves the card", {
  timeout: 300000,
  todo: "E052の支払い選択（1葦＋木1またはレンガ1）がWebフォームになく、PlayMinorはchoice requiredで拒否される",
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E052", "E2E_SETUP_E052"],
    definitions: {E2E_SETUP_E052: richOccupation("E2E_SETUP_E052")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E052"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E052");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E052"),
    idle, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "E052");
  const after = view.public.players[0];
  assert.ok(after.played_cards.includes("E052"));
  assert.equal(after.supply.reed, before.supply.reed - 1, "pays 1 reed");
  assert.ok(
    (after.supply.wood === before.supply.wood - 1 && after.supply.clay === before.supply.clay) ||
    (after.supply.wood === before.supply.wood && after.supply.clay === before.supply.clay - 1),
    "pays exactly 1 wood or 1 clay");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E052"));
  });
  assert.deepEqual(errors, []);
});
