"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {setupOccupation} = require("./support/verify.cjs");
const {drive, idleAction, playOccupation, start} = require("./support/verify-batch2.cjs");

test("A102: Grocer exposes its anytime 1 food -> top good purchase in the browser", {
  timeout: 180000,
}, async t => {
  const setup = setupOccupation("E2E_SETUP_A102", {food: 5});
  const ctx = await start(t, {
    cardIds: ["A102", "E2E_SETUP_A102"],
    definitions: {E2E_SETUP_A102: setup},
  });
  const {api, page} = ctx;
  let view = await playOccupation(ctx, "E2E_SETUP_A102");
  view = await drive(api, view, v => v.legal.includes("lessons") && !v.decision, v => idleAction(v));
  view = await playOccupation(ctx, "A102");
  assert.ok(view.public.players[0].played_cards.includes("A102"));
  const exchangeIndex = (view.free_action_hints?.exchanges ?? [])
    .findIndex(item => JSON.stringify(item).includes("A102"));
  assert.ok(exchangeIndex >= 0, "the browser must offer A102's anytime card-stack purchase");
  const stackBefore = view.public.card_stacks?.["0:A102"];
  assert.equal(stackBefore?.items?.length, 8, "A102 starts with its eight-card stack");
  assert.equal(stackBefore.items.at(-1).good, "wood", "the top of A102's stack is wood");
  const before = view.public.players[0].supply;
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${exchangeIndex}`);
  const [response] = await Promise.all([
    page.waitForResponse(r => new URL(r.url()).pathname === "/api/free" && r.request().method() === "POST"),
    page.locator("#confirm").click(),
  ]);
  const boughtText = await response.text();
  assert.equal(response.ok(), true, boughtText);
  const bought = JSON.parse(boughtText);
  const after = bought.public.players[0].supply;
  assert.equal(after.food, before.food - 1, "buying the top good costs one food");
  assert.equal(after.wood, before.wood + 1, "the top wood is added to supply");
  assert.equal(bought.public.card_stacks["0:A102"].items.length, 7,
    "the purchased top good is removed from the stack");
  const saved = await ctx.api("/api/save", {});
  assert.equal(typeof saved.save_text, "string");
  await ctx.reload();
  const loaded = await ctx.page.request.post(new URL("/api/load", page.url()).href, {
    headers: {"content-type": "application/json"},
    data: saved.save_text,
  });
  const loadedText = await loaded.text();
  assert.equal(loaded.ok(), true, loadedText);
  const restored = JSON.parse(loadedText);
  assert.equal(restored.public.players[0].supply.food, after.food);
  assert.equal(restored.public.players[0].supply.wood, after.wood);
  assert.equal(restored.public.card_stacks["0:A102"].items.length, 7);
});
