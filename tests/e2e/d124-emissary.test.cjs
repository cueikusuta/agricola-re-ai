"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, idle, playOccupation, richSetup, saveReload, start,
} = require("./support/verify-batch21.cjs");

const owner = view => view.public.players[0];

// D124 密使 (Emissary): anytime, place 1 good from personal supply that is
// not already on this card onto it to gain 1 stone; each good type once.
test("D124: the browser offers the anytime unique-good-for-stone action", {
  timeout: 300000,
  todo: "Web の free_action_hints.exchanges に D124 の anytime（PlaceUniqueGoodOnCardForGain）が含まれず、画面から実行できない",
}, async t => {
  const setup = richSetup("E2E_SETUP_D124");
  const ctx = await start(t, {
    players: 3,
    cardIds: ["D124", "E2E_SETUP_D124"],
    definitions: {E2E_SETUP_D124: setup},
  });
  const {api, page, errors} = ctx;
  let view = await driveUntil(api, ctx.view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.public.workers_placed[0] === 0 && !v.decision && v.hand.includes("E2E_SETUP_D124"),
    idle, 400);
  view = await playOccupation(ctx, "E2E_SETUP_D124");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.active_player === 0 &&
      v.hand.includes("D124") && !v.decision && !v.harvest,
    idle, 600);
  const stoneBefore = owner(view).supply.stone;
  view = await playOccupation(ctx, "D124");
  assert.ok(owner(view).played_cards.includes("D124"));
  await page.reload();
  await page.waitForFunction(() => !!state && !busy);
  const hints = await page.evaluate(() => state.free_action_hints);
  const index = (hints?.exchanges ?? []).findIndex(item => item.CardAnytime?.card_id === "D124");
  assert.ok(index >= 0, "the browser lists D124's anytime place-a-good action");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${index}`);
  const accepted = await ctx.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(accepted.ok, true, accepted.text);
  assert.equal(owner(accepted.view).supply.stone, stoneBefore + 1,
    "placing a good on the card grants 1 stone");
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("D124"));
  });
  assert.deepEqual(errors, []);
});
