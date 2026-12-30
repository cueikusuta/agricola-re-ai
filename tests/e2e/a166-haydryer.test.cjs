"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, finishHarvest, idle, playOccupation, safe, saveReload,
  setupOccupation, start,
} = require("./support/verify-batch7.cjs");

async function openA166Feeding(t) {
  const setup = setupOccupation("E2E_SETUP_A166", {food: 20, wood: 16, reed: 4});
  const ctx = await start(t, {
    players: 4,
    cardIds: ["A166", "E2E_SETUP_A166"],
    definitions: {E2E_SETUP_A166: setup},
  });
  const {api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A166");
  view = await driveUntil(api, view, v => v.legal.includes("fencing"), idle);
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1, 2]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "an empty pasture can hold the cattle");

  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0, safe);
  view = await playOccupation(ctx, "A166", "lessons");
  assert.ok(view.public.players[0].played_cards.includes("A166"));

  for (let step = 0; step < 120 && !view.harvest && !view.decision; step++) {
    if (view.public.finished) break;
    const action = safe(view);
    assert.ok(action, `no safe action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.ok(view.harvest, "the harvest round was reached");
  assert.ok([4, 7, 9, 11, 13, 14].includes(view.public.round),
    `reached harvest in round ${view.public.round}`);
  assert.equal(view.harvest?.phase, "feeding", "the harvest feeding phase is reached");

  const player = view.harvest.preview.players[0];
  const cost = Math.max(0, 4 - (player.pastures?.length ?? 0));
  assert.ok(player.supply.food >= cost,
    `the owner can pay the ${cost} food price (has ${player.supply.food})`);
  const options = view.feeding_hints?.a166_cattle_buy_options ?? [];
  assert.ok(options.length >= 1, "the A166 cattle purchase is offered in the feeding hints");
  assert.equal(view.feeding_hints?.a166_cattle_buy_cost, cost,
    "the offered price is 4 food minus 1 per pasture");
  assert.equal(typeof view.feeding_hints?.owed_food, "number",
    "the feeding hints quote the family's owed food");
  return {ctx, view, player, cost, owedFood: view.feeding_hints.owed_food};
}

// A166 草干し: immediately before each harvest the owner may buy 1 cattle for
// max(0, 4 - pastures) food. The Web feeding form offers the purchase (and the
// cattle's housing) against the pre-field state and submits it as
// `a166_cattle_buy` in the feeding plan.
test("A166: Haydryer offers to buy 1 cattle for 4 food minus 1 per pasture before each harvest", {
  timeout: 240000,
}, async t => {
  const {ctx, player, cost, owedFood} = await openA166Feeding(t);
  const {errors} = ctx;
  const reloaded = await saveReload(ctx);
  assert.equal(reloaded.harvest?.phase, "feeding", "saving and reloading keeps the feeding offer");
  assert.ok((reloaded.feeding_hints?.a166_cattle_buy_options ?? []).length >= 1,
    "the A166 purchase survives save and reload");

  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const control = ctx.page.locator("#a166Buy");
  assert.equal(await control.count(), 1, "the feeding UI must offer the A166 cattle purchase");
  await control.selectOption("0");
  const response = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  assert.equal(response.view.harvest?.phase, "breeding", "the feeding plan is accepted");
  const after = response.view.harvest.preview.players[0];
  assert.equal(animalCount(after, "cattle"), 1, "the purchased cattle is placed");
  assert.equal(after.supply.food, player.supply.food - cost - owedFood,
    "the owner pays the discounted cattle price and the family's feeding");
  const finished = await finishHarvest(ctx.api, response.view);
  assert.equal(animalCount(finished.public.players[0], "cattle"), 1,
    "the cattle remains after the harvest");
  assert.deepEqual(errors, []);
});

test("A166: declining the cattle purchase keeps the family's food only", {
  timeout: 240000,
}, async t => {
  const {ctx, player, owedFood} = await openA166Feeding(t);
  const {errors} = ctx;
  await ctx.reload();
  await ctx.page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  const control = ctx.page.locator("#a166Buy");
  assert.equal(await control.count(), 1, "the feeding UI must offer the A166 cattle purchase");
  assert.equal(await control.inputValue(), "", "the purchase starts declined");
  const response = await ctx.uiPost("/api/harvest", () => ctx.page.locator("#confirm").click());
  assert.equal(response.ok, true, response.text);
  const after = response.view.harvest.preview.players[0];
  assert.equal(animalCount(after, "cattle"), 0, "declining buys no cattle");
  assert.equal(after.supply.food, player.supply.food - owedFood,
    "declining pays only the family's feeding");
  const finished = await finishHarvest(ctx.api, response.view);
  assert.equal(animalCount(finished.public.players[0], "cattle"), 0,
    "no cattle remains after the harvest");
  assert.deepEqual(errors, []);
});
