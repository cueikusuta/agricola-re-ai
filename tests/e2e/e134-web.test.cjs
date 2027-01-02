"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {isField, setupOccupation} = require("./support/verify.cjs");
const {drive, finishHarvestApi, idleAction, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

// E134 総合農家 (Omnifarmer): each harvest, store 1 actually harvested crop
// on the card. The harvest form offers the choice; the engine rejects
// non-harvested crops. Newborn storage needs the held breeding-phase
// options in #3784 and is not covered here.
test("E134: the harvest form stores actually harvested grain and replays", {
  timeout: 300000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_E134", {food: 25, grain: 3});
  const ctx = await start(t, {
    cardIds: ["E134", "E2E_SETUP_E134"],
    definitions: {E2E_SETUP_E134: setup},
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E134");
  view = await drive(api, view,
    v => v.legal.includes("lessons") && !v.decision && v.hand.includes("E134"),
    v => idleAction(v));
  view = await playOccupation(ctx, "E134");
  assert.ok(view.public.players[0].played_cards.includes("E134"));

  view = await drive(api, view, v => v.legal.includes("farmland") && !v.decision, v => idleAction(v));
  const cell = view.public.players[0].farm.findIndex(c => c.tile === "Empty");
  assert.ok(cell >= 0, "an empty cell exists for plowing");
  view = await api("/api/play", {space: "farmland", detail: {Plow: {cell}}});
  assert.ok(isField(view.public.players[0].farm[cell]));

  view = await drive(api, view,
    v => (v.legal.includes("grain_utilization") || v.legal.includes("cultivation")) && !v.decision && v.public.players[0].supply.grain >= 1,
    v => idleAction(v));
  const sow = view.legal.includes("grain_utilization")
    ? {space: "grain_utilization", detail: {Sow: {plantings: [{cell, crop: "grain", extra: false}], bake: 0}}}
    : {space: "cultivation", detail: {Cultivate: {plow: null, plantings: [{cell, crop: "grain", extra: false}]}}};
  view = await api("/api/play", sow);
  assert.equal(view.public.players[0].farm[cell].tile.Field.crop, "grain");

  for (let step = 0; step < 120 && !view.harvest; step++) {
    const action = idleAction(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  assert.equal(view.harvest.phase, "feeding");
  await reload();
  await page.waitForFunction(() => state?.harvest && !busy);
  await page.getByRole("button", {name: "収穫の詳細を指定", exact: true}).click();
  assert.equal(await page.locator("#e134StoreCrop").count(), 1,
    "the harvest form offers the Omnifarmer storage choice");
  await page.locator("#e134StoreCrop").selectOption("grain");
  const stored = await ctx.uiPost("/api/harvest", () => page.locator("#confirm").click());
  assert.equal(stored.ok, true, stored.text);
  assert.equal(stored.view.harvest.phase, "breeding");
  view = await finishHarvestApi(api, stored.view);
  assert.ok(!view.harvest, "the harvest completed");
  const storage = view.public.card_storage?.["0"]?.E134 ?? view.public.card_storage?.[0]?.E134;
  assert.ok(storage, "E134 card storage exists after the harvest");
  assert.deepEqual(storage.stack, [{good: "grain"}], "the harvested grain was stored");
  await saveReload(ctx, loaded => {
    const reloaded = loaded.public.card_storage?.["0"]?.E134 ?? loaded.public.card_storage?.[0]?.E134;
    assert.ok(reloaded, "E134 storage survives save and reload");
    assert.deepEqual(reloaded.stack, [{good: "grain"}]);
  });
  assert.deepEqual(errors, []);
});

test("E134: decline stores nothing and non-harvested crops are rejected", {
  timeout: 300000,
}, async t => {
  const {FEED} = require("./support/verify-batch7.cjs");
  const setup = setupOccupation("E2E_SETUP_E134B", {food: 25, grain: 3});
  const ctx = await start(t, {
    cardIds: ["E134", "E2E_SETUP_E134B"],
    definitions: {E2E_SETUP_E134B: setup},
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_E134B");
  view = await drive(api, view,
    v => v.legal.includes("lessons") && !v.decision && v.hand.includes("E134"),
    v => idleAction(v));
  view = await playOccupation(ctx, "E134");
  for (let step = 0; step < 120 && !view.harvest; step++) {
    const action = idleAction(view);
    assert.ok(action, `a filler action exists at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: "None"});
  }
  assert.ok(view.harvest, "the harvest was reached");
  assert.equal(view.harvest.phase, "feeding");
  // Nothing was sown, so even though the owner holds grain from the setup,
  // storing it must fail without mutation.
  await assert.rejects(api("/api/harvest", {
    feeding: {...FEED, e134_store_crop: "grain"},
  }), /E134 requires an available crop actually harvested/);
  const next = await api("/api/harvest", {feeding: FEED});
  assert.equal(next.harvest.phase, "breeding");
  view = await finishHarvestApi(api, next);
  assert.ok(!view.harvest, "the harvest completed");
  const storage = view.public.card_storage?.["0"]?.E134 ?? view.public.card_storage?.[0]?.E134;
  assert.ok(!storage || storage.stack.length === 0, "declining stores nothing");
  await reload();
  assert.deepEqual(errors, []);
});
