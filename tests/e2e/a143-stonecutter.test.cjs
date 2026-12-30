"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

async function buyWell(t, withStonecutter) {
  const setup = setupOccupation("E2E_SETUP_A143", {food: 30, wood: 20, clay: 20, reed: 20, stone: 20});
  const cardIds = withStonecutter ? ["A143", "E2E_SETUP_A143"] : ["E2E_SETUP_A143"];
  const ctx = await start(t, {players: 3, cardIds, definitions: {E2E_SETUP_A143: setup}});
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A143");
  if (withStonecutter) {
    view = await playOccupation(ctx, "A143", "extra_lessons");
    assert.ok(view.public.players[0].played_cards.includes("A143"));
  }
  view = await driveUntil(api, view, v => v.legal.includes("major_improvement"), safe);
  const before = view.public.players[0].supply;
  view = await api("/api/play", {space: "major_improvement", detail: {Buy: {improvement: "well", instant_bake: 0}}});
  const after = view.public.players[0].supply;
  return {stoneDelta: after.stone - before.stone, woodDelta: after.wood - before.wood, ctx, view, after};
}

test("A143: Stonecutter reduces the stone cost of improvements by 1", {
  timeout: 300000,
}, async t => {
  const control = await buyWell(t, false);
  assert.equal(control.stoneDelta, -3, "without Stonecutter the Well costs 3 stone");
  assert.equal(control.woodDelta, -1, "the Well costs 1 wood");

  const discounted = await buyWell(t, true);
  assert.equal(discounted.stoneDelta, -2, "Stonecutter discounts the Well's stone cost by 1");
  assert.equal(discounted.woodDelta, -1, "the wood cost is unchanged");

  await saveReload(discounted.ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A143"));
    assert.equal(loaded.public.players[0].supply.stone, discounted.after.stone);
  });
  assert.deepEqual(discounted.ctx.errors, []);
  assert.deepEqual(control.ctx.errors, []);
});
