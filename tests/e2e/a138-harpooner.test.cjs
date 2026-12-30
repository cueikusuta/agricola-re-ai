"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

test("A138: Harpooner offers the optional 1 wood -> 1 reed + 1 food per family member on Fishing", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A138", {food: 30, wood: 5});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["A138", "E2E_SETUP_A138"],
    definitions: {E2E_SETUP_A138: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A138");
  view = await playOccupation(ctx, "A138", "extra_lessons");
  assert.ok(view.public.players[0].played_cards.includes("A138"));
  view = await driveUntil(api, view, v => v.legal.includes("fishing"), safe);
  const before = view.public.players[0];
  const fishingFood = view.public.accumulations?.fishing ?? 0;
  view = await api("/api/play", {space: "fishing", detail: "None"});
  assert.ok(view.decision, "an optional Fishing payment decision is offered");
  assert.equal(view.decision.type, "after_worker_optional");
  assert.equal(view.decision.source_card, "A138");
  assert.equal(view.decision.action, "optional_food_per_person_and_good");
  assert.equal(view.decision.cost_good, "wood");
  assert.equal(view.decision.cost_amount, 1);
  assert.equal(view.decision.food_per_person, 1);
  assert.equal(view.decision.bonus_good, "reed");
  assert.equal(view.decision.bonus_amount, 1);
  await ctx.reload();
  const accepted = await ctx.uiPost("/api/decision", () => ctx.page.locator("#afterWorkerOptionalAccept").click());
  assert.equal(accepted.ok, true, accepted.text);
  const decided = accepted.view.public.players[0];
  assert.equal(decided.supply.wood, before.supply.wood - 1, "pays 1 wood");
  assert.equal(decided.supply.reed, before.supply.reed + 1, "gains 1 reed");
  assert.equal(
    decided.supply.food,
    before.supply.food + fishingFood + before.family,
    "Fishing pays its accumulations and A138 pays 1 food per family member",
  );
  const settled = await finishHarvest(api, accepted.view);
  const after = settled.public.players[0];
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.wood, after.supply.wood);
    assert.equal(loaded.public.players[0].supply.reed, after.supply.reed);
    assert.equal(loaded.public.players[0].supply.food, after.supply.food);
  });
});
