"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  drive, finishHarvestApi, idleAction, playMinor, playOccupation, readSavedGame, safeIdle, saveReload, start,
} = require("./support/verify-b-batch.cjs");

test("B021: Hayloft Barn stores 4 food on the card and pays 1 food out of it when grain is stored", {
  timeout: 150000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B021", {wood: 3});
  const ctx = await start(t, {cardIds: ["B021", "E2E_SETUP_B021"], definitions: {E2E_SETUP_B021: setup}});
  const {page, errors, api} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B021");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  view = await playMinor(ctx, "B021");
  const afterPlay = view.public.players[0];
  assert.equal(afterPlay.supply.wood, 0, "3 wood printed cost");
  assert.ok(afterPlay.played_cards.includes("B021"));
  assert.deepEqual(view.public.card_accumulations["0"].B021, {food: 4}, "4 food starts on the card");
  let saved = await readSavedGame(ctx);
  assert.deepEqual(saved.public.card_accumulations["0"].B021, {food: 4});

  const before = afterPlay.supply;
  await ctx.reload();
  await ctx.openSpace("grain_seeds");
  const gained = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(gained.ok, true, gained.text);
  const afterGrain = gained.view.public.players[0];
  assert.equal(afterGrain.supply.grain, before.grain + 1, "the grain action stores 1 grain");
  assert.equal(afterGrain.supply.food, before.food + 1, "storing grain pays 1 food from the card");
  assert.deepEqual(gained.view.public.card_accumulations["0"].B021, {food: 3},
    "one of the four card foods is consumed");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].supply.grain, afterGrain.supply.grain);
    assert.equal(loaded.public.players[0].supply.food, afterGrain.supply.food);
  });
  saved = await readSavedGame(ctx);
  assert.deepEqual(saved.public.card_accumulations["0"].B021, {food: 3});

  let familyBefore = gained.view.public.players[0].family;
  let receipts = 1;
  let current = gained.view;
  for (let step = 0; step < 300 && receipts < 4 && !current.public.finished; step++) {
    if (current.decision) assert.fail(`unexpected decision ${current.decision.type}`);
    if (current.harvest) { current = await finishHarvestApi(api, current); continue; }
    if (current.legal.includes("grain_seeds")) {
      const grainBefore = current.public.players[0].supply.grain;
      current = await api("/api/play", {space: "grain_seeds", detail: "None"});
      if (current.public.players[0].supply.grain > grainBefore) receipts++;
      continue;
    }
    const action = safeIdle(current);
    assert.ok(action, `no idle action at round ${current.public.round}`);
    current = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(receipts, 4, "four grain receipts empty the card");
  assert.equal((current.public.card_accumulations?.["0"]?.B021?.food) ?? 0, 0,
    "the card's food counter is exhausted");
  assert.equal(current.public.players[0].family, familyBefore + 1,
    "emptying the card grants the no-room family growth once");
  assert.equal(current.public.players[0].newborns, 1, "the grown family member is a newborn");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].family, familyBefore + 1);
  });
  saved = await readSavedGame(ctx);
  assert.equal(saved.public.card_uses_game["B021:empty_trigger:Food:0"], 1,
    "the one-time empty trigger is recorded");
  assert.deepEqual(errors, []);
});
