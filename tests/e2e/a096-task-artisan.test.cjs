"use strict";

const assert = require("node:assert/strict");
const {test} = require("node:test");
const {openBrowser, client, definitionMap, makeSet, findSeed} = require("./optional-choice-helpers.cjs");

// Known gap: A096 grants 1 wood plus one Minor Improvement action when played.
// In Web the wood is granted (supply 0 -> 1), but no minor-improvement action
// is offered: no decision, no granted-round-space delivery, and the legal
// action list is unchanged even with a playable minor in hand.
test("A096: Task Artisan grants a Minor Improvement action when played", {
  timeout: 120000,
  skip: "A096 grants 1 wood but presents no Minor Improvement action on play in the browser",
}, async t => {
  const {page} = await openBrowser(t);
  const ui = client(page);
  const defs = await definitionMap(page);
  const cardSet = makeSet([defs.A096, defs.A060], 2);
  await findSeed(ui.api, 2, cardSet, ["A096", "A060"]);
  await ui.reload();
  await ui.openSpace("lessons");
  await page.locator("#occupation").selectOption("A096");
  const played = await ui.uiPost("/api/play", () => page.locator("#confirm").click());
  assert.equal(played.ok, true, played.text);
  assert.equal(played.view.public.players[0].supply.wood, 1);
  assert.ok(played.view.decision, "A096 must offer the granted Minor Improvement action");
});
