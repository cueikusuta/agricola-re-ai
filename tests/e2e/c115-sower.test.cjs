"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C115: Sower stacks a reed per major improvement and offers its anytime reed exchange", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C115",
    {food: 20, wood: 10, clay: 10, reed: 10, stone: 10, grain: 5, vegetable: 3});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C115", "E2E_SETUP_C115"],
    definitions: {E2E_SETUP_C115: setup},
  });
  const {api, errors} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C115");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C115"),
    quietPick, 400);
  view = await playOccupation(ctx, "C115");
  assert.ok(view.public.players[0].played_cards.includes("C115"));
  view = await driveUntil(api, view,
    v => v.legal.includes("major_improvement") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest,
    quietPick, 400);
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  const saved = await api("/api/save", {});
  const game = JSON.parse(saved.save_text).game;
  assert.equal(game.public.card_accumulations?.["0"]?.C115?.reed, 1,
    "1 reed is placed on C115 after building a major improvement");
  const exchanges = view.free_action_hints?.exchanges ?? [];
  assert.ok(exchanges.some(action => action.CardAnytime?.card_id === "C115"),
    "C115 must expose its anytime move/sow exchange in the Web free actions");
  const takeAction = exchanges.find(action =>
    action.CardAnytime?.card_id === "C115" &&
    action.CardAnytime?.effect_index === 1);
  assert.ok(takeAction, "C115 offers moving the stored reed back to supply");
  const reedBefore = view.public.players[0].supply.reed;
  view = await api("/api/free", {action: takeAction});
  assert.equal(view.public.players[0].supply.reed, reedBefore + 1,
    "the stored reed leaves the card for the owner's supply");
  const afterTake = await api("/api/save", {});
  const loaded = JSON.parse(afterTake.save_text).game;
  assert.equal(loaded.public.card_accumulations?.["0"]?.C115?.reed ?? 0, 0,
    "the card's reed counter is empty after the move");
  assert.deepEqual(errors, []);
});
