"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A066: Feeding Dish gives 1 grain when using an animal market while already keeping that animal", {
  timeout: 180000,
}, async t => {
  const setup1 = setupOccupation("E2E_SETUP_A066_1", {wood: 4, food: 12});
  const setup2 = {
    id: "E2E_SETUP_A066_2", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 1}}],
  };
  const ctx = await start(t, {
    cardIds: ["A066", "E2E_SETUP_A066_1", "E2E_SETUP_A066_2"],
    definitions: {E2E_SETUP_A066_1: setup1, E2E_SETUP_A066_2: setup2},
  });
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A066_1");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "E2E_SETUP_A066_2");
  assert.equal(view.public.players[0].pet, "sheep", "one sheep is kept at home");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A066");
  assert.ok(view.public.players[0].played_cards.includes("A066"));

  view = await drive(api, view,
    v => v.legal.includes("sheep_market") && !v.decision && (v.public.animal_accumulations?.sheep_market ?? 0) > 0,
    v => idleAction(v));
  await reload();
  const accumulated = view.public.animal_accumulations.sheep_market;
  const before = view.public.players[0].supply.grain;
  await ctx.openSpace("sheep_market");
  if (accumulated > 0) await page.locator("#discard").fill(String(accumulated));
  const used = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  const after = used.view.public.players[0];
  assert.equal(after.supply.grain, before + 1, "the owner already kept a sheep, so A066 grants 1 grain");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.grain, after.supply.grain);
    assert.ok(loaded.public.players[0].played_cards.includes("A066"));
  });
  assert.deepEqual(errors, []);
});
