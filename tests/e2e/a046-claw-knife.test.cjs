"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playMinor, playOccupation, saveReload, start} = require("./support/verify-batch2.cjs");

test("A046: Claw Knife places 1 food on each of the next 2 round spaces after using the Sheep Market", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A046", {wood: 10, food: 8});
  const ctx = await start(t, {cardIds: ["A046", "E2E_SETUP_A046"], definitions: {E2E_SETUP_A046: setup}});
  const {page, errors, api, reload} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A046");
  view = await drive(api, view,
    v => v.legal.includes("fencing") && !v.decision,
    v => v.legal.includes("forest") ? ["forest", "None"] : idleAction(v));
  view = await api("/api/play", {space: "fencing", detail: {Fence: {pastures: [[1]]}}});
  assert.equal(view.public.players[0].pastures.length, 1, "exactly one pasture exists");
  view = await drive(api, view, v => v.legal.includes("meeting_place") && !v.decision, v => idleAction(v));
  await reload();
  view = await playMinor(ctx, "A046");
  const played = view.public.players[0];
  assert.ok(played.played_cards.includes("A046"));

  view = await drive(api, view, v => v.legal.includes("sheep_market") && !v.decision, v => idleAction(v));
  await reload();
  const round = view.public.round;
  const before = view.public.players[0];
  const accumulated = view.public.animal_accumulations?.sheep_market ?? 0;
  assert.ok(accumulated >= 1, "the Sheep Market holds sheep");
  await ctx.openSpace("sheep_market");
  await page.locator("#animalPastures").fill("0:2");
  if (accumulated > 2) await page.locator("#pet").check();
  if (accumulated > 3) await page.locator("#discard").fill(String(accumulated - 3));
  const used = await ctx.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(used.ok, true, used.text);
  const after = used.view.public.players[0];
  const deliveries = after.round_space_deliveries;
  const first = round + 1;
  if (first <= 14) {
    const collected = used.view.public.round > round;
    if (!collected) {
      assert.ok(deliveries[String(first)], `delivery on round ${first}`);
      assert.equal(deliveries[String(first)][0].card_id, "A046");
      assert.deepEqual(deliveries[String(first)][0].payload, {good: {good: "food", amount: 1}});
      assert.equal(after.supply.food, before.supply.food, "round r+1 food is not collected yet");
    } else {
      assert.equal(after.supply.food, before.supply.food + 1, "round r+1 food is collected when that round starts");
      assert.equal(deliveries[String(first)], undefined);
    }
  }
  const second = round + 2;
  if (second <= 14) {
    assert.ok(deliveries[String(second)], `delivery on round ${second}`);
    assert.equal(deliveries[String(second)][0].card_id, "A046");
    assert.deepEqual(deliveries[String(second)][0].payload, {good: {good: "food", amount: 1}});
  }
  await saveReload(ctx, loaded => {
    assert.ok(loaded.public.players[0].played_cards.includes("A046"));
    assert.equal(loaded.public.players[0].pastures.length, 1);
  });
  assert.deepEqual(errors, []);
});
