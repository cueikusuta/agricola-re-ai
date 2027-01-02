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

test("E064: Simple Oven offers an optional on-play Bake Bread (declinable) and a 1 grain -> 3 food slot", {
  timeout: 120000,
}, async t => {
  const {ctx, view} = await preparedWithOven(t, "E064", {clay: 2, grain: 2, food: 10});
  const {page, errors, api, reload} = ctx;
  const before = view.public.players[0];
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E064");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const offer = played.view.decision;
  assert.equal(offer?.type, "registered_bake_grant", "on-play Bake Bread is offered");
  assert.equal(offer.source_card, "E064");
  const source = offer.sources.find(entry => entry.source.minor === "simple_oven");
  assert.deepEqual(source, {source: {minor: "simple_oven"}, max_grain: 1, food_per_grain: 3});

  await page.getByRole("button", {name: "使う窯を選ぶ"}).click();
  assert.equal(await page.locator("#editorTitle").textContent(), "E064：パン焼き");
  assert.match(await page.locator("#typedBakingFields").textContent(), /簡易窯：小麦1 → 食料/);
  assert.equal(await page.locator("#typedBake0").getAttribute("max"), "1",
    "the baking slot is capped at 1 grain per action");
  await page.locator("#cancel").click();

  const declined = await ctx.uiPost("/api/decision", () =>
    page.getByRole("button", {name: "辞退する"}).click());
  assert.equal(declined.ok, true, declined.text);
  const afterDecline = declined.view.public.players[0];
  assert.ok(afterDecline.played_cards.includes("E064"), "E064 is played");
  assert.equal(afterDecline.supply.clay, before.supply.clay - 2, "E064 costs 2 clay");
  assert.equal(afterDecline.supply.grain, before.supply.grain, "declining the on-play bake spends no grain");
  assert.equal(afterDecline.supply.food, before.supply.food, "declining the on-play bake gives no food");

  let ready = await advanceUntil(api, declined.view, v => v.legal.includes("grain_utilization") && !v.decision);
  const beforeBake = ready.public.players[0];
  await reload();
  await ctx.openSpace("grain_utilization");
  await page.locator("#typedBakingMode").selectOption("sources");
  const cap = await page.request.post(new URL("/api/play", page.url()).href, {
    data: {
      space: "grain_utilization",
      detail: {BakeWithSources: {baking: [{source: {minor: "simple_oven"}, grain: 2}]}},
    },
  });
  assert.equal(cap.ok(), false, "2 grains in one Bake Bread action is rejected");
  await page.locator("#typedBake0").fill("1");
  const normal = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(normal.ok, true, normal.text);
  assert.equal(normal.view.public.players[0].supply.grain, beforeBake.supply.grain - 1, "bake uses 1 grain");
  assert.equal(normal.view.public.players[0].supply.food, beforeBake.supply.food + 3, "bake gives 3 food");

  const settled = normal.view.harvest ? await advanceUntil(api, normal.view, v => !v.harvest && !v.decision) : normal.view;
  const restored = await saveReload(page);
  assert.deepEqual(restored.view.public.players[0].supply, settled.public.players[0].supply,
    "save -> load preserves the baked supplies");
  assert.deepEqual(errors, []);
});
