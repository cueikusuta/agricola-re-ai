"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

test("A102: Grocer exposes its anytime 1 food -> top good purchase in the browser", {
  timeout: 120000,
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.A102], 2);
  await findSeed(ui.api, 2, cardSet, ["A102"]);
  await ui.reload();
  await ui.openSpace("lessons");
  await page.locator("#occupation").selectOption("A102");
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.ok(played.view.public.players[0].played_cards.includes("A102"));
  const hints = await page.evaluate(() => state.free_action_hints);
  const exchangeIndex = (hints?.exchanges ?? []).findIndex(item => JSON.stringify(item).includes("A102"));
  assert.ok(exchangeIndex >= 0, "the browser must offer A102's anytime card-stack purchase");
  const stackBefore = played.view.public.card_stacks?.["0:A102"];
  assert.equal(stackBefore?.items?.length, 8, "A102 starts with its eight-card stack");
  assert.equal(stackBefore.items.at(-1).good, "wood", "the top of A102's stack is wood");
  const before = played.view.public.players[0].supply;
  assert.ok(before.food >= 1, "the fixture holds at least one food");
  await page.locator("#free").click();
  await page.locator("#freeKind").selectOption(`exchange:${exchangeIndex}`);
  const bought = await ui.uiPost("/api/free", () => page.locator("#confirm").click());
  assert.equal(bought.ok, true, bought.text);
  const after = bought.view.public.players[0].supply;
  assert.equal(after.food, before.food - 1, "buying the top good costs one food");
  assert.equal(after.wood, before.wood + 1, "the top wood is added to supply");
  assert.equal(bought.view.public.card_stacks["0:A102"].items.length, 7,
    "the purchased top good is removed from the stack");
});
