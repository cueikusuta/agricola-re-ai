"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {advanceUntil, prepare, playOccupation, saveReload, setupOccupation} = require("./support/verify.cjs");

async function preparedWithOven(t, cardId, gains) {
  const setupId = `E2E_SETUP_${cardId}`;
  const setup = setupOccupation(setupId, gains);
  const ctx = await prepare(t, [cardId, setup], [cardId, setupId]);
  const {api, reload, page} = ctx;
  await reload();
  let view = await playOccupation(api, page, ctx, setupId);
  view = await advanceUntil(api, view, v => v.legal.includes("meeting_place") && !v.decision);
  return {ctx, view};
}

test("E063: Iron Oven grants an optional immediate Bake Bread (1 grain -> 6 food) and a 1-per-action slot", {
  timeout: 120000,
}, async t => {
  const {ctx, view} = await preparedWithOven(t, "E063", {stone: 3, grain: 2, food: 10});
  const {page, errors, api, reload} = ctx;
  const before = view.public.players[0];
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E063");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const offer = played.view.decision;
  assert.equal(offer?.type, "registered_bake_grant", "on-play Bake Bread is offered");
  assert.equal(offer.source_card, "E063");
  const source = offer.sources.find(entry => entry.source.minor === "iron_oven");
  assert.deepEqual(source, {source: {minor: "iron_oven"}, max_grain: 1, food_per_grain: 6});

  await page.getByRole("button", {name: "使う窯を選ぶ"}).click();
  assert.equal(await page.locator("#editorTitle").textContent(), "E063：パン焼き");
  assert.match(await page.locator("#typedBakingFields").textContent(), /鉄窯：小麦1 → 食料/);
  const input = page.locator("#typedBake0");
  assert.equal(await input.getAttribute("max"), "1", "the baking slot is capped at 1 grain per action");

  const overCap = await page.request.post(new URL("/api/decision", page.url()).href, {
    data: {decision_id: offer.decision_id, baking_sources: [{source: {minor: "iron_oven"}, grain: 2}]},
  });
  assert.equal(overCap.ok(), false, "2 grains in one action is rejected");
  assert.equal(overCap.status(), 400);

  await input.fill("1");
  const baked = await ctx.uiPost("/api/decision", () => page.locator("#confirm").click());
  assert.equal(baked.ok, true, baked.text);
  const afterOnPlay = baked.view.public.players[0];
  assert.ok(afterOnPlay.played_cards.includes("E063"), "E063 is played");
  assert.equal(afterOnPlay.supply.stone, before.supply.stone - 3, "E063 costs 3 stone");
  assert.equal(afterOnPlay.supply.grain, before.supply.grain - 1, "on-play bake uses 1 grain");
  assert.equal(afterOnPlay.supply.food, before.supply.food + 6, "on-play bake gives 6 food");
  assert.notEqual(baked.view.decision?.type, "registered_bake_grant");

  let ready = await advanceUntil(api, baked.view, v => v.legal.includes("grain_utilization") && !v.decision);
  const beforeBake = ready.public.players[0];
  await reload();
  await ctx.openSpace("grain_utilization");
  await page.locator("#typedBakingMode").selectOption("sources");
  await page.locator("#typedBake0").fill("1");
  const normal = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(normal.ok, true, normal.text);
  assert.equal(normal.view.public.players[0].supply.grain, beforeBake.supply.grain - 1, "bake uses 1 grain");
  assert.equal(normal.view.public.players[0].supply.food, beforeBake.supply.food + 6, "bake gives 6 food");

  const settled = normal.view.harvest ? await advanceUntil(api, normal.view, v => !v.harvest && !v.decision) : normal.view;
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, settled.public.players[0].supply,
    "save -> load preserves the baked supplies");
  assert.deepEqual(errors, []);
});
