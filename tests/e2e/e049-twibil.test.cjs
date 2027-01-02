"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playMinor, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch23.cjs");

// E049 両頭つるはし (Twibil): minor improvement, cost 1 stone, 1 printed point.
// Whenever any player builds at least 1 wooden room, the owner gains 1 food.
test("E049: building a wooden room grants 1 food to the Twibil owner", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E049", "E2E_SETUP_E049"],
    definitions: {E2E_SETUP_E049: richOccupation("E2E_SETUP_E049")},
  });
  const {api, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E049"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E049");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("E049"),
    idle, 600);
  const before = view.public.players[0];
  view = await playMinor(ctx, "E049");
  assert.ok(view.public.players[0].played_cards.includes("E049"));
  assert.equal(view.public.players[0].supply.stone, before.supply.stone - 1, "pays 1 stone");
  assert.equal(view.standings.scores[0].categories.cards, 1, "printed 1 point");

  view = await driveUntil(api, view,
    v => v.legal.includes("farm_expansion") && v.public.active_player === 0 &&
      !v.decision && !v.harvest &&
      (v.detail_hints?.farm_expansion?.room_cells ?? []).length > 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0],
    idle, 600);
  const cell = view.detail_hints.farm_expansion.room_cells[0];
  const foodBefore = view.public.players[0].supply.food;
  const roomsBefore = view.public.players[0].farm.filter(item => item.tile === "Room").length;
  view = await api("/api/play", {space: "farm_expansion", detail: {Build: {rooms: [cell], stables: []}}});
  const after = view.public.players[0];
  assert.equal(after.farm.filter(item => item.tile === "Room").length, roomsBefore + 1, "a wooden room is built");
  assert.equal(after.supply.food, foodBefore + 1, "building a wooden room grants 1 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E049"));
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
  assert.deepEqual(errors, []);
});
