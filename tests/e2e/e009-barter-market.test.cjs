"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  animalCount, driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch22.cjs");

const owner = view => view.public.players[0];

// E009 物々交換所 (Barter): on play, exchange 2 building resources for
// 1 sheep (printed max 2 times); the card goes into the left player's hand.
test("E009: the on-play exchange trades 2 building resources for 1 sheep and passes left", {
  timeout: 300000,
}, async t => {
  const ctx = await start(t, {
    players: 4,
    cardIds: ["E009", "E2E_SETUP_E009"],
    definitions: {E2E_SETUP_E009: richSetup("E2E_SETUP_E009")},
  });
  const {api, errors, page} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_E009"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_E009");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.active_player === 0 &&
      v.hand.includes("E009") && !v.decision && !v.harvest,
    idle, 600);

  await ctx.reload();
  await ctx.openSpace("meeting_place");
  await page.locator("#minor").selectOption("E009");
  await page.locator("#coopPayment").selectOption("1");
  const played = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  view = played.view;
  assert.equal(owner(view).supply.wood, 8, "2 wood are paid for the sheep exchange");
  assert.equal(animalCount(owner(view), "sheep"), 1, "1 sheep is gained");
  const saved = JSON.parse((await api("/api/save", {})).save_text);
  assert.ok(saved.game.cards.hands[1].includes("E009"),
    "E009 passes into the left player's hand instead of the owner's played area");
  assert.ok(!owner(view).played_cards.includes("E009"));
  await saveReload(ctx, loaded => {
    assert.ok(!loaded.public.players[0].played_cards.includes("E009"));
    assert.equal(animalCount(loaded.public.players[0], "sheep"), 1);
  });
  assert.deepEqual(errors, []);
});
