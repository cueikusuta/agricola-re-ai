"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, playOccupation, setupOccupation, start, quietPick,
} = require("./support/verify-batch17.cjs");

test("C101: Stall Holder offers its anytime 2 grain exchange in the Web free actions", {
  timeout: 240000,
  todo: "C101 Stall Holder's anytime exchange (pay 2 grain for 1 bonus point and 1/2/3/4/5 food) is not offered in the Web free-action picker; free_action_hints has no exchanges and #freeKind lists only generic actions.",
}, async t => {
  const setup = setupOccupation("E2E_SETUP_C101", {food: 20, grain: 5});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["C101", "E2E_SETUP_C101"],
    definitions: {E2E_SETUP_C101: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_C101");
  view = await driveUntil(api, view,
    v => v.legal.includes("lessons") && v.public.workers_placed[0] === 0 &&
      v.public.active_player === 0 && !v.decision && !v.harvest && v.hand.includes("C101"),
    quietPick, 400);
  view = await playOccupation(ctx, "C101");
  assert.ok(view.public.players[0].played_cards.includes("C101"));
  const exchanges = view.free_action_hints?.exchanges ?? [];
  assert.ok(exchanges.some(action => action.CardAnytime?.card_id === "C101"),
    "C101 must expose its anytime exchange in free_action_hints");

  await ctx.reload();
  await page.locator("#free").click();
  const options = await page.locator("#freeKind option").evaluateAll(list =>
    list.map(option => option.value + ":" + option.textContent));
  assert.ok(options.some(option => option.includes("C101")),
    "the C101 exchange must appear in the browser free-action picker: " + JSON.stringify(options));
  assert.deepEqual(errors, []);
});
