"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  playMinor, revealActionButton, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B023: Final Scenario makes the round-14 action space available privately before round 14", {
  timeout: 150000,
}, async t => {
  const ctx = await start(t, {cardIds: ["B023"]});
  const {errors} = ctx;
  const view = await playMinor(ctx, "B023");
  assert.ok(view.public.round < 14, "the card is played before round 14");
  assert.ok(view.public.players[0].played_cards.includes("B023"));
  assert.ok(view.available.includes("farm_redevelopment"),
    "the round-14 action space (改築・柵) is revealed early to its owner");
  assert.equal(view.legal.includes("farm_redevelopment") || view.available.includes("farm_redevelopment"), true);

  await ctx.reload();
  const button = await revealActionButton(ctx, "farm_redevelopment");
  assert.ok(button, "the early round-14 action space is shown on the action board");
  assert.equal(await button.isVisible(), true);

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("B023"));
    assert.ok(loaded.available.includes("farm_redevelopment"), "the early reveal survives save and reload");
  });
  assert.deepEqual(errors, []);
});
