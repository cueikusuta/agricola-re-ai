"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveQuiet, openHand, playOccupation, readSave, richOccupation, saveReload, start,
} = require("./support/verify-batch25.cjs");

// E123 資材ためこみ屋 (Resource Hoarder): on play pile 6 building goods
// (bottom stone, clay, stone, reed, wood, clay top); may pay with consecutive
// topmost goods when building a room, improvement, or renovating.
test("E123: the card stack pays the top clay of a major improvement", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E123", "E2E_SETUP_E123"],
    definitions: {E2E_SETUP_E123: richOccupation("E2E_SETUP_E123")},
  });
  const {api, errors} = ctx;
  let view = await openHand(ctx, "E2E_SETUP_E123", "E123");
  view = await playOccupation(ctx, "E123");
  assert.ok(view.public.players[0].played_cards.includes("E123"));
  let save = await readSave(ctx);
  let stack = save.game.public.card_stacks["0:E123"];
  assert.ok(stack, "the E123 stack is stored on the card");
  assert.deepEqual(stack.items.map(item => item.good), ["stone", "clay", "stone", "reed", "wood", "clay"]);
  view = await driveQuiet(api, view,
    v => v.legal.includes("major_improvement") && v.public.active_player === 0 &&
      v.public.workers_placed[0] < v.public.work_quota[0]);
  const clayBefore = view.public.players[0].supply.clay;
  view = await api("/api/play", {
    space: "major_improvement",
    detail: {Buy: {improvement: "fireplace2", instant_bake: 0}},
  });
  assert.ok(view.public.players[0].improvements.includes("fireplace2"));
  assert.equal(view.public.players[0].supply.clay, clayBefore - 1,
    "the top card clay pays one of the two clay and only one clay leaves the supply");
  save = await readSave(ctx);
  stack = save.game.public.card_stacks["0:E123"];
  assert.equal(stack.items.length, 5, "the top clay was consumed from the card");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("E123"));
    assert.equal(loaded.public.players[0].supply.clay, clayBefore - 1);
  });
  assert.deepEqual(errors, []);
});
