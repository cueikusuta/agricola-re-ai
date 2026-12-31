"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField, setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

const NON_FOOD = ["clay_pit", "reed_bank", "forest", "copse", "grove"];

test("A064: Barley Mill pays 1 wood plus 4 clay and gains 1 food per harvested grain field", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A064", {wood: 6, clay: 8, stone: 4, food: 16, grain: 2});
  const ctx = await start(t, {cardIds: ["A064", "E2E_SETUP_A064"], definitions: {E2E_SETUP_A064: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A064");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  const beforePlay = view.public.players[0];
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A064");
  await page.locator("#coopPayment").selectOption("0");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const afterPlay = played.view.public.players[0];
  assert.ok(afterPlay.played_cards.includes("A064"));
  assert.equal(afterPlay.supply.wood, beforePlay.supply.wood - 1, "1 wood is always paid");
  assert.equal(afterPlay.supply.clay, beforePlay.supply.clay - 4, "the 4-clay alternative is paid");
  view = played.view;

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(isField(view.public.players[0].farm[cell]));
  view = await drive(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) && !v.decision && v.public.players[0].supply.grain >= 1,
    v => idleAction(v));
  const sow = view.legal.includes("grain_utilization")
    ? {space: "grain_utilization", detail: {Sow: {plantings: [{cell, crop: "grain", extra: false}], bake: 0}}}
    : {space: "cultivation", detail: {Cultivate: {plow: null, plantings: [{cell, crop: "grain", extra: false}]}}};
  view = await api("/api/play", sow);
  assert.equal(view.public.players[0].farm[cell].tile.Field.crop, "grain", "a growing grain field exists");

  for (let guard = 0; guard < 60 && view.public.round < 4; guard++) {
    if (view.harvest) throw new Error("unexpected harvest before round 4");
    assert.equal(view.decision, null, `unexpected decision ${view.decision?.type}`);
    const action = idleAction(view);
    assert.ok(action, `no idle action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1] ?? "None"});
  }
  assert.equal(view.public.round, 4, "the round-4 harvest round is reached");
  const foodBeforeHarvest = view.public.players[0].supply.food;
  let current = view;
  for (let guard = 0; guard < 20 && !current.harvest; guard++) {
    assert.equal(current.decision, null, `unexpected decision ${current.decision?.type}`);
    const space = NON_FOOD.find(id => current.legal.includes(id));
    assert.ok(space, `no non-food action at round ${current.public.round}`);
    current = await api("/api/play", {space, detail: "None"});
  }
  assert.ok(current.harvest, "the harvest starts at the end of round 4");
  const preview = current.harvest.preview.players[0];
  assert.equal(preview.supply.food, foodBeforeHarvest + 1,
    "A064 grants 1 food for the harvested grain field");
  assert.equal(preview.supply.grain, current.public.players[0].supply.grain + 1,
    "the grain field itself yields 1 grain");
  const finished = await finishHarvestApi(api, current);
  const settled = finished.public.players[0];
  assert.equal(settled.supply.food, preview.supply.food - 2 * preview.family,
    "after the harvest feeding (2 food per family member), the A064 +1 food survives in the supply");
  assert.equal(settled.supply.grain, preview.supply.grain,
    "the field's grain yield is kept because feeding used stored food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A064"));
    assert.equal(loaded.public.players[0].supply.food, settled.supply.food);
    assert.equal(loaded.public.players[0].supply.grain, settled.supply.grain);
  });
  assert.deepEqual(errors, []);
});
