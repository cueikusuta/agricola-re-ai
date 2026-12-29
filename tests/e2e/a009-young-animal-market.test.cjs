"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {drive, idleAction, leftNeighborHand, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A009: Young Animal Market exchanges 1 sheep for 1 cattle and passes left", {
  timeout: 150000,
}, async t => {
  const setup = {
    id: "E2E_SETUP_A009", kind: "occupation", cost: [], points: 0,
    effects: [{OnPlayGainAnimal: {animal: "sheep", amount: 1}}],
  };
  const ctx = await start(t, {cardIds: ["A009", "E2E_SETUP_A009"], definitions: {E2E_SETUP_A009: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A009");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  const before = view.public.players[0];
  assert.equal(before.pet, "sheep");
  await reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("A009");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  const after = played.view.public.players[0];
  assert.equal(after.pet, "cattle", "the sheep becomes a cattle");
  assert.equal(after.played_cards.includes("A009"), false, "traveling minor passes left");
  const hand = await leftNeighborHand(ctx);
  assert.equal(hand.filter(id => id === "A009").length, 1, "the left neighbour's hand receives A009");
  await saveReload(ctx, loaded => {
    assert.equal(loaded.public.players[0].pet, "cattle");
    assert.equal(loaded.public.players[0].played_cards.includes("A009"), false);
  });
  assert.deepEqual(errors, []);
});
