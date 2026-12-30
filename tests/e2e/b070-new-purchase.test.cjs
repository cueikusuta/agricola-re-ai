"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {
  driveUntil, finishHarvest, playMinor, playOccupation, safe, saveReload, setupOccupation, start,
} = require("./support/verify-batch7.cjs");

// B070 新規購入: stays face-up in its owner's played area and before each
// harvest round the owner may buy up to 1 grain (2 food) and 1 vegetable
// (4 food). The Web offers each purchase as an optional decision.
test("B070: New Purchase stays in play and offers the optional harvest-round purchases", {
  timeout: 240000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_B070", {food: 30});
  const ctx = await start(t, {
    players: 2,
    cardIds: ["B070", "E2E_SETUP_B070"],
    definitions: {E2E_SETUP_B070: setup},
  });
  const {api, errors, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_B070");
  view = await driveUntil(api, view,
    v => v.legal.includes("meeting_place") && v.public.workers_placed[0] === 0, safe);
  view = await playMinor(ctx, "B070");
  assert.ok(view.public.players[0].played_cards.includes("B070"),
    "B070 stays face-up in its owner's played area");

  const bought = new Map();
  let offeredAtRound = null;
  for (let step = 0; step < 400 && !(bought.has("grain") && bought.has("vegetable")); step++) {
    if (view.harvest) {
      view = await finishHarvest(api, view);
      continue;
    }
    if (view.decision) {
      assert.equal(view.decision.type, "b070_crop_purchase");
      assert.ok([4, 7, 9, 11, 13, 14].includes(view.public.round),
        `the purchase is offered at the harvest round start (round ${view.public.round})`);
      assert.ok(view.public.players[0].played_cards.includes("B070"),
        "B070 remains in the played area at the harvest round");
      const gainKind = (view.decision.receive.grain ?? 0) > 0 ? "grain" : "vegetable";
      const price = gainKind === "grain" ? 2 : 4;
      assert.equal(view.decision.give.food, price);
      const foodBefore = view.public.players[0].supply.food;
      await saveReload(ctx, loaded => {
        assert.equal(loaded.decision?.type, "b070_crop_purchase");
      });
      assert.equal(await page.locator("#b070Buy").isVisible(), true,
        "the browser offers the optional purchase");
      const response = await ctx.uiPost("/api/decision", () => page.locator("#b070Buy").click());
      assert.equal(response.ok, true, response.text);
      view = response.view;
      const after = view.public.players[0].supply;
      assert.equal(after[gainKind], (bought.get(gainKind) ?? 0) + 1);
      assert.equal(after.food, foodBefore - price);
      bought.set(gainKind, after[gainKind]);
      offeredAtRound = view.public.round;
      continue;
    }
    const action = safe(view);
    assert.ok(action, `no action at round ${view.public.round}`);
    view = await api("/api/play", {space: action[0], detail: action[1]});
  }
  assert.equal(offeredAtRound, 4, "the first harvest round offers the purchases");
  assert.equal(bought.get("grain"), 1, "2 food bought 1 grain");
  assert.equal(bought.get("vegetable"), 1, "4 food bought 1 vegetable");
  assert.deepEqual(errors, []);
});
