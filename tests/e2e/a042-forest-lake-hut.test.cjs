"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A042: Forest Lake Hut adds 1 wood to Fishing and 1 food to Forest", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A042", {clay: 2, food: 2});
  const ctx = await start(t, {cardIds: ["A042", "E2E_SETUP_A042"], definitions: {E2E_SETUP_A042: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A042");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const before = view.public.players[0];
  view = await playMinor(ctx, "A042");
  const played = view.public.players[0];
  assert.ok(played.played_cards.includes("A042"));
  assert.equal(played.supply.clay, before.supply.clay - 2, "A042 costs 2 clay");

  view = await drive(api, view, v => v.legal.includes("fishing") && !v.decision, v => idleAction(v));
  await reload();
  const beforeFish = view.public.players[0];
  await ctx.openSpace("fishing");
  const fished = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(fished.ok, true, fished.text);
  const afterFish = fished.view.public.players[0];
  assert.equal(afterFish.supply.wood, beforeFish.supply.wood + 1, "Fishing adds 1 wood");
  assert.equal(afterFish.supply.food, beforeFish.supply.food + 2, "Fishing still gives its 2 food");

  view = await drive(api, fished.view,
    v => v.legal.includes("forest") && !v.decision, v => idleAction(v));
  await reload();
  const beforeForest = view.public.players[0];
  await ctx.openSpace("forest");
  const cut = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(cut.ok, true, cut.text);
  const afterForest = cut.view.public.players[0];
  assert.equal(afterForest.supply.food, beforeForest.supply.food + 1, "Forest adds 1 food");
  assert.ok(afterForest.supply.wood > beforeForest.supply.wood, "Forest still gives its wood");
  await saveReload(ctx, loaded => {
    const restored = loaded.public.players[0];
    assert.equal(restored.supply.food, afterForest.supply.food);
    assert.equal(restored.supply.wood, afterForest.supply.wood);
    assert.ok(restored.played_cards.includes("A042"));
  });
  assert.deepEqual(errors, []);
});
