"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {
  BASE, drive, idleAction, leftNeighborHand, playMinor, playOccupation, saveReload, start,
} = require("./support/verify-b-batch.cjs");

// Issue #3921: B145 薪木集め prints "when you renovate, 1 wood may replace
// 1 reed". With B145 in play and no reed in stock, B001 裕福な生活's printed
// renovation is unaffordable while the wood payment is legal, so the Web game
// must offer exactly that payment (PendingKind::RenovationPayment with
// ordinary: false) instead of dropping the renovation. Answering it has to pay
// 1 wood rather than a reed, renovate the house, pass B001 left and resume
// play.
test("B145: the Web offers and settles the wood renovation payment without a reed", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_RENOVATION_WOOD", {wood: 4});
  const ctx = await start(t, {
    players: 3,
    cardIds: ["B001", "B145", "E2E_SETUP_RENOVATION_WOOD"],
    definitions: {E2E_SETUP_RENOVATION_WOOD: setup},
  });
  const {api} = ctx;

  // 4 wood pays B001 (3 wood) plus the wood-for-reed replacement (1 wood).
  let view = await playOccupation(ctx, "E2E_SETUP_RENOVATION_WOOD");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "B145");
  view = await drive(
    api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  assert.equal(view.public.players[0].supply.reed, 0, "the fixture owns no reed");
  assert.ok(
    view.public.players[0].played_cards.includes("B145"),
    "B145 must be in play for the wood payment",
  );

  view = await playMinor(ctx, "B001");
  const decision = view.decision;
  assert.ok(decision, "the granted renovation must be offered, not dropped");
  assert.equal(decision.type, "renovate_offer");
  assert.equal(decision.source_card, "B001");
  assert.equal(decision.payment_choice, true, "the owner owns the payment choice");
  assert.equal(decision.ordinary, false, "the printed charge needs a reed");
  assert.deepEqual(decision.payment, [], "no printed payment is offered");
  assert.ok(decision.wood, "the wood payment is quoted");
  const woodPaid = decision.wood.payment
    .filter(part => part.good === "wood")
    .reduce((sum, part) => sum + part.amount, 0);
  assert.equal(woodPaid, 1, "B145 replaces the reed with exactly one wood");

  const afterPlay = view.public.players[0];
  const rejected = await ctx.page.request.post(new URL("/api/decision", BASE).href, {
    data: {decision_id: decision.decision_id, renovation_confirmed: true},
  });
  assert.equal(rejected.ok(), false, "the printed charge cannot be confirmed without a reed");

  // A real save restores the same payment wait.
  await saveReload(ctx, loaded => {
    assert.equal(loaded.decision?.type, "renovate_offer", "the offer survives a save");
    assert.equal(loaded.decision.ordinary, false);
    assert.equal(loaded.decision.decision_id, decision.decision_id);
  });

  await ctx.reload();
  const resolved = await ctx.uiPost("/api/decision", () => ctx.page.evaluate(() => {
    document.querySelector("#renovationPaymentWood").click();
  }));
  assert.equal(resolved.ok, true, resolved.text);
  const after = resolved.view.public.players[0];
  assert.equal(after.house, "clay", "the wood payment renovates the house");
  assert.equal(after.supply.reed, 0, "no reed was paid");
  assert.equal(after.supply.wood, afterPlay.supply.wood - 1, "one wood replaced the reed");
  assert.equal(after.supply.clay, afterPlay.supply.clay - 2, "the two-clay house cost was paid");
  assert.equal(resolved.view.decision ?? null, null, "no payment decision is left");
  assert.deepEqual(
    await leftNeighborHand(ctx).then(hand => hand.filter(id => id === "B001")),
    ["B001"],
    "B001 passes left after the payment resolves",
  );
});
