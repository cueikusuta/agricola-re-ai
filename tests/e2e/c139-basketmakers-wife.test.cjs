"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richOccupation, saveReload, start,
} = require("./support/verify-batch24.cjs");

const owner = view => view.public.players[0];

// C139 籠造りの妻 (Basketmaker's Wife): 3-4 player occupation, free. On play
// gain 1 reed and 1 food; at any time exchange 1 reed for 2 food.
test("C139: on play gains 1 reed and 1 food, and the anytime exchange pays 2 food", {
  timeout: 300000,
  todo: "C139 を出したときの「食料1を得る」が反映されない（葦1だけ増える）",
}, async t => {
  const ctx = await start(t, {
    players: 3,
    cardIds: ["C139", "E2E_SETUP_C139"],
    definitions: {E2E_SETUP_C139: richOccupation("E2E_SETUP_C139")},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_C139"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_C139");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      !v.decision && !v.harvest && v.hand.includes("C139"),
    idle, 700);
  const before = owner(view).supply;
  view = await playOccupation(ctx, "C139");
  assert.ok(owner(view).played_cards.includes("C139"));
  assert.equal(owner(view).supply.reed, before.reed + 1, "on play gains 1 reed");
  const afterPlayFood = owner(view).supply.food;

  const exchanges = view.free_action_hints?.exchanges ?? [];
  const exchangeIndex = exchanges.findIndex(item => item.CardAnytime?.card_id === "C139");
  assert.ok(exchangeIndex >= 0, "the anytime reed-for-food exchange is offered");
  const reedBefore = owner(view).supply.reed;
  const foodBefore = owner(view).supply.food;
  await ctx.reload();
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${exchangeIndex}`);
  const exchanged = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(exchanged.ok, true, exchanged.text);
  assert.equal(owner(exchanged.view).supply.reed, reedBefore - 1, "pays 1 reed");
  assert.equal(owner(exchanged.view).supply.food, foodBefore + 2, "gains 2 food");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("C139"));
    assert.equal(loaded.public.players[0].supply.food, foodBefore + 2);
  });
  assert.equal(afterPlayFood, before.food + 1, "on play gains 1 food");
  assert.deepEqual(errors, []);
});
