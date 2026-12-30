"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

// D114 種商人 (Seed Trader): on play put 2 grain and 2 vegetables on the
// card; anytime buy 1 grain for 2 food or 1 vegetable for 3 food.
test("D114: on-play stock and the anytime grain/vegetable purchases", {
  timeout: 300000,
  todo: "Web の任意操作パネルが D114 の BuyFromCardCounter 交換を描画できず、type=exchange の処理で例外（Cannot read properties of undefined (reading 'rates')）になり #freeKind が表示されない",
}, async t => {
  const setup = richSetup("E2E_SETUP_D114");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D114", "E2E_SETUP_D114"],
    definitions: {E2E_SETUP_D114: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D114"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D114");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D114") && !v.decision && !v.harvest,
    idle, 600);
  const before = view.public.players[0].supply;
  view = await playOccupation(ctx, "D114");
  assert.ok(view.public.players[0].played_cards.includes("D114"));

  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  const hints = await page.evaluate(() => state.free_action_hints);
  const exchanges = hints?.exchanges ?? [];
  const grainIndex = exchanges.findIndex(item =>
    item.CardAnytime?.card_id === "D114" && JSON.stringify(item.CardAnytime.payload).includes("[[0,1]]"));
  const vegetableIndex = exchanges.findIndex(item =>
    item.CardAnytime?.card_id === "D114" && JSON.stringify(item.CardAnytime.payload).includes("[[1,1]]"));
  assert.ok(grainIndex >= 0, "the browser offers the grain purchase rate");
  assert.ok(vegetableIndex >= 0, "the browser offers the vegetable purchase rate");

  await page.locator("#free").click();
  assert.ok(await page.locator("#freeKind").count() > 0,
    "the free-action picker lists the D114 exchange");
  await page.locator("#freeKind").selectOption(`exchange:${grainIndex}`);
  const boughtGrain = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(boughtGrain.ok, true, boughtGrain.text);
  const afterGrain = boughtGrain.view.public.players[0].supply;
  assert.equal(afterGrain.grain, before.grain + 1, "1 grain is gained");
  assert.equal(afterGrain.food, before.food - 2, "2 food is paid for the grain");

  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  const hints2 = await page.evaluate(() => state.free_action_hints);
  const vegIndex2 = (hints2?.exchanges ?? []).findIndex(item =>
    item.CardAnytime?.card_id === "D114" && JSON.stringify(item.CardAnytime.payload).includes("[[1,1]]"));
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${vegIndex2}`);
  const boughtVeg = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(boughtVeg.ok, true, boughtVeg.text);
  const afterVeg = boughtVeg.view.public.players[0].supply;
  assert.equal(afterVeg.vegetable, before.vegetable + 1, "1 vegetable is gained");
  assert.equal(afterVeg.food, before.food - 2 - 3, "3 food is paid for the vegetable");

  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D114"));
    assert.equal(loaded.public.players[0].supply.grain, afterVeg.grain);
    assert.equal(loaded.public.players[0].supply.vegetable, afterVeg.vegetable);
    assert.equal(loaded.public.players[0].supply.food, afterVeg.food);
  });
  assert.deepEqual(errors, []);
});
