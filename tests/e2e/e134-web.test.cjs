"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField} = require("./support/verify.cjs");
const {
  drive, finishHarvestApi, idleAction, playOccupation, saveReload, start,
} = require("./support/verify-batch2.cjs");
const {reachFeeding, richOccupation} = require("./support/verify-batch24.cjs");
const {FEED} = require("./support/verify-batch7.cjs");

// E134 総合農家 (Omnifarmer): at each harvest the owner may store 1 crop that
// was actually harvested this field phase (or 1 newborn) on the card, and once
// per game exchange 2/3/4/5 distinct stored items for 3/5/7/9 bonus points.
// The engine already validated both (PR #3769, #4128); these tests cover the
// real-browser owner choices. Both games use the shared E2E setup occupation
// (food 25, grain 3, vegetable 2, ...) only to reach a round-4 harvest with
// resources in hand; the stored crop itself always comes from a field that was
// really sown and reaped. Storing a newborn needs the breeding-phase option set
// that is still held in draft #3784, so it is not exercised here (see #4820).

async function playE134(t, id) {
  const ctx = await start(t, {
    players: 2,
    cardIds: ["E134", id],
    definitions: {[id]: richOccupation(id)},
  });
  let view = await drive(ctx.api, ctx.view,
    v => v.legal.includes("lessons") && !v.decision && v.hand.includes(id),
    v => idleAction(v), 60);
  view = await playOccupation(ctx, id);
  view = await drive(ctx.api, view,
    v => v.legal.includes("lessons") && !v.decision && v.hand.includes("E134"),
    v => idleAction(v), 60);
  view = await playOccupation(ctx, "E134");
  assert.ok(view.public.players[0].played_cards.includes("E134"),
    "E134 is played as an occupation");
  assert.ok(!view.harvest, "E134 is in play before the round-4 harvest");
  return {ctx, view};
}

test("E134: the harvest form stores an actually harvested crop and survives replay", {
  timeout: 300000,
}, async t => {
  const {ctx, view: played} = await playE134(t, "E2E_SETUP_E134");
  const {api, page, errors, reload} = ctx;
  let view = played;

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision,
    v => idleAction(v), 40);
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  assert.ok(cell >= 0, "an empty cell exists for plowing");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(isField(view.public.players[0].farm[cell]));

  view = await drive(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation"))
      && !v.decision && v.public.players[0].supply.grain >= 1,
    v => idleAction(v), 40);
  const sow = view.legal.includes("grain_utilization")
    ? {space: "grain_utilization", detail: {Sow: {plantings: [{cell, crop: "grain", extra: false}], bake: 0}}}
    : {space: "cultivation", detail: {Cultivate: {plow: null, plantings: [{cell, crop: "grain", extra: false}]}}};
  view = await api("/api/play", sow);
  assert.equal(view.public.players[0].farm[cell].tile.Field.crop, "grain",
    "the grain field is standing before the harvest");
  // Pin the field receipt independently of the stock: the standing field
  // starts with its full sown stack and the round-4 field phase takes exactly
  // one crop out of it.
  const remainingBefore = view.public.players[0].farm[cell].tile.Field.remaining;
  assert.ok(remainingBefore >= 1, "the sown field stands with at least one crop");

  for (let step = 0; step < 160 && !view.harvest; step++) {
    assert.equal(view.decision, null, `no decision at round ${view.public.round}`);
    const action = idleAction(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  assert.equal(view.harvest.phase, "feeding");
  // The feeding preview already contains the field phase, so its grain is the
  // receipt the Omnifarmer choice has to come out of.
  const projectedGrain = view.harvest.preview.players[0].supply.grain;
  assert.ok(projectedGrain >= 1, "this harvest really reaped at least one grain");

  await reload();
  await page.waitForFunction(() => state?.harvest?.phase === "feeding" && !busy);
  await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  assert.equal(await page.locator("#e134StoreCrop").count(), 1,
    "the harvest form offers the Omnifarmer storage choice");
  await page.locator("#e134StoreCrop").selectOption("grain");
  const stored = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(stored.ok, true, stored.text);
  assert.equal(stored.view.harvest.phase, "breeding", "the feeding phase settled");

  view = await finishHarvestApi(api, stored.view);
  assert.ok(!view.harvest, "the harvest completed");
  const player = view.public.players[0];
  assert.deepEqual(view.public.card_storage?.["0"]?.E134?.stack, [{good: "grain"}],
    "the harvested grain sits on E134 instead of in the supply");
  assert.equal(player.farm[cell].tile?.Field?.crop, "grain",
    "the reaped field keeps standing after the harvest");
  assert.equal(player.farm[cell].tile.Field.remaining, remainingBefore - 1,
    "the field phase took exactly one crop out of the reaped field");
  assert.equal(player.supply.grain, projectedGrain - 1,
    "exactly the stored crop left this harvest's receipts");
  await saveReload(ctx, loaded => {
    assert.deepEqual(loaded.public.card_storage?.["0"]?.E134?.stack, [{good: "grain"}],
      "the stored crop survives save and reload");
    assert.ok(loaded.public.players[0].played_cards.includes("E134"));
  });
  assert.deepEqual(errors, []);
});

test("E134: decline stores nothing and a crop from stock only is rejected", {
  timeout: 300000,
}, async t => {
  const {ctx, view: played} = await playE134(t, "E2E_SETUP_E134B");
  const {api, page, errors, reload} = ctx;
  const view = await reachFeeding(api, played, idleAction);
  assert.equal(view.public.round, 4, "the round-4 harvest was reached");
  assert.equal(view.harvest.phase, "feeding");
  const owner = view.public.players[0];
  assert.ok(owner.supply.grain >= 1,
    "the owner holds grain in stock, so a stock-based storage would be tempting");
  const projectedGrain = view.harvest.preview.players[0].supply.grain;
  assert.equal(projectedGrain, owner.supply.grain,
    "nothing was sown, so this field phase reaps no crop at all");

  // No receipts: an existing stock grain (and a stock vegetable) must not be
  // storable on the card, and the rejection must not touch the game state.
  await assert.rejects(api("/api/harvest", {
    feeding: {...FEED, e134_store_crop: "grain"},
  }), /E134 requires an available crop actually harvested this field phase/);
  await assert.rejects(api("/api/harvest", {
    feeding: {...FEED, e134_store_crop: "vegetable"},
  }), /E134 requires an available crop actually harvested this field phase/);

  await reload();
  await page.waitForFunction(() => state?.harvest?.phase === "feeding" && !busy);
  await page.locator("#actions").getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  assert.equal(await page.locator("#e134StoreCrop").count(), 1,
    "the harvest form still offers the choice when the owner declines");
  assert.equal(await page.locator("#e134StoreCrop").inputValue(), "",
    "the storage select defaults to declining");
  const declined = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(declined.ok, true, declined.text);
  assert.equal(declined.view.harvest.phase, "breeding");

  const finished = await finishHarvestApi(api, declined.view);
  assert.ok(!finished.harvest, "the harvest completed");
  assert.ok(!finished.public.card_storage?.["0"]?.E134,
    "declining stores nothing on the card");
  assert.equal(finished.public.players[0].supply.grain, owner.supply.grain,
    "the rejected submissions and the decline left the grain stock untouched");
  await saveReload(ctx, loaded => {
    assert.ok(!loaded.public.card_storage?.["0"]?.E134,
      "no phantom E134 storage appears after save and reload");
  });
  assert.deepEqual(errors, []);
});
